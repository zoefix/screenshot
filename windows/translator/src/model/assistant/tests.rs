//! An assistant that follows a script.

use std::collections::BTreeMap;
use std::sync::mpsc;
use std::thread;

use screenshot_translate::{Image, Item, Kind};
use serde_json::json;

use super::*;
use crate::model::Asker;

enum Step {
    Say(String),
    /// Waits for a question.
    Ask,
    /// Says nothing more, and does not go either.
    Stay,
}
use Step::{Ask, Say, Stay};

fn ready(sees: bool) -> Step {
    Say(json!({ "ready": { "model": "m", "sees": sees } }).to_string())
}

fn say(text: &str) -> Step {
    Say(json!({ "say": text }).to_string())
}

fn trouble(kind: AssistantTrouble) -> Step {
    Say(json!({ "trouble": { "kind": kind, "code": "x" } }).to_string())
}

fn end() -> Step {
    Say(json!({ "end": true }).to_string())
}

fn start() -> Step {
    say(r#"{"items":[{"id":1,"text":"開始"}"#)
}

fn save() -> Step {
    say(r#",{"id":2,"text":"儲存"}"#)
}

/// Stands for the program that asks an assistant, and goes at the end of its script. Returns everything that it was
/// told.
fn with<T>(script: &[Step], work: impl FnOnce(&Helper<'_>) -> T) -> (T, Vec<String>) {
    let ((bell, inbox), (ask, asked)) = (mpsc::channel(), mpsc::channel());
    let lines = bell.clone();
    thread::scope(|scope| {
        let assistant = scope.spawn(move || {
            let mut questions = Vec::new();
            for step in script {
                match step {
                    Say(line) => drop(lines.send(Heard::Line(line.clone()))),
                    Ask => questions.extend(asked.recv()),
                    Stay => {
                        questions.extend(asked);
                        return questions;
                    }
                }
            }
            let _ = lines.send(Heard::End);
            questions.extend(asked);
            questions
        });
        let result = {
            let tell = move |line: String| drop(ask.send(line));
            let helper = Helper { patience: Duration::from_millis(50), ..Helper::new(&tell, bell, inbox) };
            work(&helper)
        };
        (result, assistant.join().unwrap())
    })
}

fn blocks(texts: &[&str]) -> Vec<Block> {
    let block = |(id, text): (u32, &&str)| Block { id, kind: Kind::Button, text: (*text).into(), max_chars: 0 };
    (1..).zip(texts).map(block).collect()
}

/// The texts, and why there are not more of them.
type Found = (BTreeMap<u32, String>, Option<ModelProblem>);

/// Also returns what the assistant was told.
fn translate(script: &[Step], texts: &[&str]) -> (Found, Vec<String>) {
    with(script, |helper| {
        let (items, stop) = (Mutex::new(Vec::<Item>::new()), Stop::default());
        let (target, glossary, without) = ("zh-Hant", &[], &[]);
        let asker = Asker { partner: helper, target, glossary, without, stop: &stop, tell: &|_| {} };
        let verdict = asker.translate(&blocks(texts), None, &|new| items.lock().unwrap().extend(new));
        let items = items.into_inner().unwrap().into_iter().map(|item| (item.id, item.text));
        (items.collect(), verdict.problem)
    })
}

fn both() -> BTreeMap<u32, String> {
    [(1, "開始".to_owned()), (2, "儲存".to_owned())].into()
}

#[test]
fn a_question_and_its_answer() {
    let words = [say("{\"items\":[{\"id\":1,\"te"), say("xt\":\"開始\"},{\"id\":2,\"text\":\"儲存\"}]}")];
    let script: Vec<Step> = [ready(true), Ask].into_iter().chain(words).chain([end()]).collect();
    let (result, questions) = translate(&script, &["Start", "Save"]);
    assert_eq!(result, (both(), None));
    assert!(questions.len() == 1 && questions[0].contains("Start") && questions[0].contains("zh-Hant"));
    assert!(!questions[0].contains('\n'));
}

#[test]
fn what_is_missing_is_asked_for_once_more() {
    let (result, questions) = translate(&[ready(true), Ask, start(), end(), Ask, save(), end()], &["Start", "Save"]);
    assert_eq!(result, (both(), None));
    assert!(questions.len() == 2 && !questions[1].contains("Start"));
}

#[test]
fn what_went_wrong_is_known() {
    for (kind, problem) in [
        (AssistantTrouble::Missing, ModelProblem::Missing),
        (AssistantTrouble::Old, ModelProblem::TooOld),
        (AssistantTrouble::Strange, ModelProblem::Strange),
        (AssistantTrouble::Login, ModelProblem::SignedOut),
        (AssistantTrouble::Limit, ModelProblem::NoCredit),
        (AssistantTrouble::Offline, ModelProblem::Unreachable),
        (AssistantTrouble::Slow, ModelProblem::NoAnswer),
        (AssistantTrouble::Model, ModelProblem::UnknownModel),
        (AssistantTrouble::Other, ModelProblem::Other { status: 0 }),
    ] {
        let (result, questions) = translate(&[trouble(kind)], &["Start"]);
        assert_eq!((result.1, questions.len()), (Some(problem), 0), "{kind:?}");
        let (result, _) = translate(&[ready(true), Ask, say("{"), trouble(kind)], &["Start"]);
        assert_eq!(result.1, Some(problem), "{kind:?}");
    }
}

/// It is asked again after a moment, but there is nobody any more.
#[test]
fn one_that_has_no_time_stays_that_way() {
    let (result, questions) = translate(&[ready(true), Ask, trouble(AssistantTrouble::Busy)], &["Start"]);
    assert_eq!((result.1, questions.len()), (Some(ModelProblem::Overloaded), 1));
}

/// A model may go on about something else for minutes, and nothing here says that it ends.
#[test]
fn nobody_waits_for_what_comes_after_the_last_translation() {
    let (result, _) = translate(&[ready(true), Ask, start(), save(), say("And now"), Stay], &["Start", "Save"]);
    assert_eq!(result, (both(), None));
}

#[test]
fn an_answer_that_goes_on_is_stopped_before_the_next_question() {
    let script = [ready(true), Ask, start(), Ask, say("And now"), end(), Ask, start(), end()];
    let job = Job { target: "zh-Hant".into(), blocks: blocks(&["Start"]), glossary: Vec::new(), image: None };
    let ((), questions) = with(&script, |helper| {
        for _ in 0..2 {
            let (found, mut reply) = (Mutex::new(0), helper.reply(&job.blocks));
            let take = |items: Vec<Item>| *found.lock().unwrap() += items.len();
            helper.ask(&job, &[], &mut reply, &Stop::default(), &take).unwrap();
            assert_eq!(found.into_inner().unwrap(), 1);
        }
    });
    assert!(questions.len() == 3 && questions[1] == STOP);
}

#[test]
fn silence_is_no_answer() {
    let nonsense = |line: &str| Say(line.to_owned());
    for script in [
        vec![],
        vec![nonsense("nonsense")],
        vec![ready(true)],
        vec![ready(true), Ask],
        vec![nonsense("[]")],
        vec![end()],
    ] {
        let (result, _) = translate(&script, &["Start"]);
        assert_eq!(result, (BTreeMap::new(), Some(ModelProblem::NoAnswer)));
    }
}

#[test]
fn only_who_sees_gets_the_picture() {
    let picture = Image { base64: "AAAA".repeat(500_000), media_type: "image/png".into() };
    let job = Job { target: "ja".into(), blocks: blocks(&["Start"]), glossary: Vec::new(), image: Some(picture) };
    for (sees, without) in [(true, vec![]), (false, vec![]), (true, vec![ModelWish::Image])] {
        let ((), questions) = with(&[ready(sees), Ask, end()], |helper| {
            helper.ask(&job, &without, &mut helper.reply(&job.blocks), &Stop::default(), &|_| {}).unwrap();
        });
        assert_eq!(questions[0].contains("AAAA"), sees && without.is_empty());
    }
}

#[test]
fn everything_stops_at_the_end() {
    let job = Job { target: "ja".into(), blocks: blocks(&["Start"]), glossary: Vec::new(), image: None };
    let start = Instant::now();
    with(&[Say(json!({ "wait": 900 }).to_string()), ready(true), Ask, Stay], |helper| {
        let stop = Stop::default();
        thread::scope(|scope| {
            let asking = scope.spawn(|| helper.ask(&job, &[], &mut helper.reply(&job.blocks), &stop, &|_| {}));
            thread::sleep(Duration::from_millis(30));
            stop.end();
            assert!(asking.join().unwrap().is_err());
        });
    });
    assert!(start.elapsed() < Duration::from_secs(30));
}
