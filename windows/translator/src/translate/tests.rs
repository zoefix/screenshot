//! A whole translation, without any picture that somebody would have to read: the texts of the page are known, the
//! service answers from memory, and what is written is only a note.

use screenshot_reading::Area;
use screenshot_translation::{ModelOptions, ModelProtocol, ModelWish, SecretPolicy};

use super::*;
use crate::pretend::asked;
use crate::pretend::speech::stream;
use crate::testing::{FakeService, Notes, Paper, Question, Reply, access, area, block, glossary, job, picture};

const QUESTION: &str = "Are you sure you want to delete this file?";

/// Answers from a list. What is not on it is missing in the answer.
fn listed(list: &'static [(&str, &str)]) -> FakeService {
    FakeService::new(move |question, _| answer(question, list))
}

fn answer(question: &Question, list: &[(&str, &str)]) -> Reply {
    let translation = |(id, text): (u32, String)| {
        let known = list.iter().find(|(original, _)| *original == text)?;
        Some((id, known.1))
    };
    let texts: Vec<(u32, &str)> = asked(&question.body).into_iter().filter_map(translation).collect();
    Reply { body: stream(ModelProtocol::Chat, &texts, true), ..Reply::default() }
}

/// Nothing of it has been looked at yet.
fn page(texts: &[&str]) -> TranslationPage {
    let block = |(id, text): (u32, &&str)| PageBlock { language: None, ..block(id, text, "") };
    let blocks = (1..).zip(texts).map(block).collect();
    TranslationPage { blocks, target: "zh-Hant".into(), ..TranslationPage::default() }
}

fn asking(page: TranslationPage) -> TranslateJob {
    TranslateJob { model: Some(access("https://example.com/v1")), ..job(page) }
}

/// How a translation has ended, and what there was to hear until then.
struct Heard {
    outcome: Result<Outcome, Problem>,
    notes: Notes,
}

fn translate(job: &TranslateJob, service: &FakeService, paper: &Paper) -> Heard {
    let notes = Notes::default();
    let outcome = {
        let say = notes.say();
        let tools =
            Tools { read: &|_, _| panic!("the page is known"), letterer: paper, web: service, jpeg: &|_, _, _| None };
        super::translate(&picture(400, 400), job, None, &tools, &Errand::new(7, &say))
    };
    Heard { outcome, notes }
}

fn texts(ending: &Heard) -> Vec<(u32, String)> {
    ending.notes.texts()
}

fn expected(texts: &[(u32, &str)]) -> Vec<(u32, String)> {
    texts.iter().map(|(id, text)| (*id, (*text).to_owned())).collect()
}

const LIST: &[(&str, &str)] = &[(QUESTION, "要刪除這個檔案嗎？"), ("Delete the file", "刪除檔案")];

#[test]
fn a_model_translates_what_this_computer_cannot() {
    let service = listed(LIST);
    let job = asking(page(&[QUESTION, "https://example.com/help", "Delete the file"]));
    let ending = translate(&job, &service, &Paper::default());
    assert_eq!(ending.outcome, Ok(Outcome { is_refined: true, ..Outcome::default() }));
    assert_eq!(texts(&ending), expected(&[(1, "要刪除這個檔案嗎？"), (3, "刪除檔案")]));
    let news = ending.notes.news();
    let [Answer::Page { id: 7, page }, Answer::Refining { id: 7 }, Answer::Lettered { .. }] = &news[..] else {
        panic!("{news:?}")
    };
    assert_eq!(page.blocks.iter().map(|block| block.is_kept).collect::<Vec<_>>(), [false, true, false]);
    assert_eq!((page.source.as_deref(), page.target.as_str()), (Some("en"), "zh-Hant"));
    let questions = service.questions();
    assert_eq!((questions.len(), questions[0].ids()), (1, vec![1, 3]));
    assert!(questions[0].body.contains(r#"\"max_chars\":99"#) && questions[0].body.contains("image/png"));
    let blocks = ending.notes.lettered().concat();
    assert!(blocks.iter().all(|block| block.origin == Origin::Model && !block.is_truncated));
}

#[test]
fn nobody_is_asked_about_the_other_way_of_writing_chinese() {
    let service = listed(&[]);
    let ending = translate(&asking(page(&["打开软件设置", "在这台电脑上选择文件夹"])), &service, &Paper::default());
    assert_eq!(ending.outcome, Ok(Outcome::default()));
    assert_eq!(texts(&ending)[0], (1, "開啟軟體設定".to_owned()));
    assert!(service.questions().is_empty());
    assert!(ending.notes.lettered().concat().iter().all(|block| block.origin == Origin::Dictionary));
}

#[test]
fn without_anybody_the_rest_stays() {
    let nobody = Ok(Outcome { problem: Some(TranslationProblem::NobodyToAsk), ..Outcome::default() });
    let paper = Paper::default();
    let ending = translate(&job(page(&[QUESTION])), &listed(&[]), &paper);
    assert_eq!(ending.outcome, nobody);
    assert!(ending.notes.news().len() == 1 && paper.wanted().is_empty(), "there is nothing to measure");
    let mixed = page(&[QUESTION, "打开软件设置，选择电脑上的文件夹"]);
    let ending = translate(&job(mixed), &listed(&[]), &paper);
    assert_eq!(ending.outcome, nobody);
    assert_eq!(texts(&ending), expected(&[(2, "開啟軟體設定，選擇電腦上的資料夾")]));
    // The user has given a translation for all that there is.
    let fixed = TranslateJob { glossary: glossary(&[("Aurora", Some("極光"))]), ..job(page(&["Aurora", "42"])) };
    let ending = translate(&fixed, &listed(&[]), &paper);
    assert_eq!((ending.outcome.as_ref(), texts(&ending)), (Ok(&Outcome::default()), expected(&[(1, "極光")])));
}

#[test]
fn whatever_fails_the_results_stay() {
    let service = FakeService::new(|question, number| match number {
        0 => answer(question, &[("Delete the file", "刪掉檔案")]),
        _ => Reply { status: 402, body: "{}".into(), ..Reply::default() },
    });
    // The missing one is asked for once more, and then there is no money left.
    let ending = translate(&asking(page(&["Delete the file", QUESTION])), &service, &Paper::default());
    let outcome = ending.outcome.as_ref().unwrap();
    assert_eq!((outcome.is_refined, outcome.model_problem), (false, Some(ModelProblem::NoCredit)));
    assert_eq!(texts(&ending), expected(&[(1, "刪掉檔案")]));
}

const LONG: &str = "永遠刪除這個檔案";

#[test]
fn a_model_is_asked_for_shorter_words() {
    let service = FakeService::new(|question, number| match number {
        0 => answer(question, &[(QUESTION, "要刪除嗎？"), ("Delete", LONG)]),
        _ => answer(question, &[("Delete", "刪除")]),
    });
    let ending = translate(&asking(page(&[QUESTION, "Delete"])), &service, &Paper::default().room(2, 5));
    assert_eq!(ending.outcome, Ok(Outcome { is_refined: true, ..Outcome::default() }));
    assert_eq!(texts(&ending), expected(&[(1, "要刪除嗎？"), (2, "刪除")]));
    assert!(ending.notes.lettered().concat().iter().all(|block| !block.is_truncated));
    let questions = service.questions();
    assert_eq!((questions.len(), questions[1].ids()), (2, vec![2]));
    assert!(questions[0].body.contains(r#"\"max_chars\":5"#) && questions[1].body.contains(r#"\"max_chars\":3"#));
}

#[test]
fn without_shorter_ones_they_are_cut_off() {
    let service = listed(&[("Delete", LONG)]);
    let ending = translate(&asking(page(&[QUESTION, "Delete"])), &service, &Paper::default().room(2, 5));
    assert_eq!(texts(&ending), expected(&[(2, LONG)]));
    assert!(ending.notes.lettered().concat()[0].is_truncated);
}

#[test]
fn card_numbers_stay_on_this_computer() {
    let mut page = page(&[QUESTION, "Delete the file"]);
    page.secrets = vec![vec![page.blocks[1].area], vec![area(300.0, 300.0, 40.0, 20.0)]];
    let service = listed(LIST);
    let ending = translate(&asking(page.clone()), &service, &Paper::default());
    assert_eq!(ending.outcome, Ok(Outcome { secrets: 2, ..Outcome::default() }));
    assert!(service.questions().is_empty() && ending.notes.news().len() == 1);
    // Once the user agrees, everything goes but the texts that touch them.
    let covering = TranslateJob { secrets: SecretPolicy::Cover, ..asking(page.clone()) };
    let ending = translate(&covering, &service, &Paper::default());
    assert_eq!(ending.outcome, Ok(Outcome { is_refined: true, ..Outcome::default() }));
    assert_eq!(service.questions()[0].ids(), [1]);
    // Nothing leaves this computer with a model on it.
    let local = TranslateJob { model: Some(access("http://localhost:11434/v1")), ..job(page) };
    translate(&local, &service, &Paper::default());
    assert_eq!(service.questions()[1].ids(), [1, 2]);
}

#[test]
fn a_picture_only_goes_to_a_model_that_looks_at_it() {
    let (usual, mut blind, mut unwanted, mut wiser) = {
        let access = access("https://example.com/v1");
        (access.clone(), access.clone(), access.clone(), access)
    };
    blind.model.traits.sees = Some(false);
    unwanted.options = ModelOptions { sends_picture: false, ..ModelOptions::default() };
    wiser.model.traits.refuse(&[ModelWish::Image]);
    for (access, is_expected) in [(usual, true), (blind, false), (unwanted, false), (wiser, false)] {
        let service = listed(LIST);
        translate(&TranslateJob { model: Some(access), ..job(page(&[QUESTION])) }, &service, &Paper::default());
        assert_eq!(service.questions()[0].body.contains("image_url"), is_expected);
    }
}

#[test]
fn what_a_model_refuses_is_told() {
    let service = FakeService::new(|question, _| {
        if question.body.contains("image_url") {
            return Reply { status: 400, body: r#"{"error":"no images"}"#.into(), ..Reply::default() };
        }
        answer(question, LIST)
    });
    let ending = translate(&asking(page(&[QUESTION])), &service, &Paper::default());
    assert_eq!(ending.outcome.unwrap().refused, [ModelWish::Image]);
}

/// Nobody pays twice for the same words, and what is in the picture already does not come again.
#[test]
fn an_earlier_job_counts() {
    let service = listed(LIST);
    let mut job = asking(page(&[QUESTION, "Delete the file", "打开软件设置，选择电脑上的文件夹"]));
    (job.finished, job.lettered) = (vec![1], Some(vec![1, 3]));
    let ending = translate(&job, &service, &Paper::default());
    assert_eq!(service.questions()[0].ids(), [2]);
    assert_eq!(texts(&ending), expected(&[(2, "刪除檔案")]));
}

#[test]
fn nothing_to_do_is_said_at_once() {
    let ending = |texts: &[&str]| translate(&asking(page(texts)), &listed(&[]), &Paper::default());
    for (texts, problem) in
        [(vec![], TranslationProblem::NoText), (vec!["1,234.50", "42"], TranslationProblem::NothingToDo)]
    {
        let ending = ending(&texts);
        assert_eq!(ending.outcome, Ok(Outcome { problem: Some(problem), ..Outcome::default() }));
        assert!(ending.notes.lettered().is_empty());
    }
}

#[test]
fn a_text_without_a_place_is_translated_but_not_written() {
    let ending = translate(&asking(page(&[QUESTION])), &listed(LIST), &Paper::with([]));
    let blocks = ending.notes.lettered().concat();
    assert!(blocks.len() == 1 && blocks[0].area == Area::default() && blocks[0].text == "要刪除這個檔案嗎？");
}

#[test]
fn nonsense_gets_no_translation() {
    let mut job = asking(page(&[QUESTION]));
    job.target = "../x".into();
    assert_eq!(translate(&job, &listed(&[]), &Paper::default()).outcome, Err(Problem::Failed));
}

#[test]
fn everything_stops_when_nobody_waits() {
    let service = FakeService::new(|_, _| Reply { never_ends: true, ..Reply::default() });
    let (notes, start) = (Notes::default(), Instant::now());
    let say = notes.say();
    let errand = Errand::new(7, &say);
    let tools =
        Tools { read: &|_, _| Err(Problem::Failed), letterer: &Paper::default(), web: &service, jpeg: &|_, _, _| None };
    let outcome = thread::scope(|scope| {
        let job = asking(page(&[QUESTION]));
        let (tools, errand) = (&tools, &errand);
        let translation = scope.spawn(move || super::translate(&picture(400, 400), &job, None, tools, errand));
        while service.questions().is_empty() {
            thread::sleep(Duration::from_millis(2));
        }
        errand.stop().end();
        translation.join().unwrap()
    });
    assert_eq!(outcome, Err(Problem::Stopped));
    assert!(start.elapsed() < Duration::from_secs(30) && notes.lettered().is_empty());
}

#[test]
fn words_of_the_user_are_written_the_same_way() {
    let (paper, service) = (Paper::default(), listed(&[]));
    let letter = |texts: &[(u32, &str)]| {
        let notes = Notes::default();
        let outcome = {
            let say = notes.say();
            let texts = texts.iter().map(|(id, text)| (*id, (*text).to_owned())).collect();
            let job = LetterJob { scale: 2.0, page: page(&[QUESTION, "Delete the file"]), texts };
            let tools =
                Tools { read: &|_, _| Err(Problem::Failed), letterer: &paper, web: &service, jpeg: &|_, _, _| None };
            super::letter(&picture(400, 400), &job, &tools, &Errand::new(7, &say))
        };
        assert_eq!(outcome, Ok(Outcome::default()));
        notes.lettered()
    };
    let blocks = letter(&[(2, "移到垃圾桶"), (9, "沒有這一塊")]).concat();
    let [one] = &blocks[..] else { panic!("there is one of them") };
    assert_eq!((one.id, one.text.as_str(), one.origin), (2, "移到垃圾桶", Origin::User));
    assert!(one.area.width > 0.0 && !one.is_truncated);
    // The others limit its room.
    assert_eq!(paper.wanted(), [Some(vec![2])]);
    let nothing = letter(&[]);
    assert!(nothing.len() == 1 && nothing[0].is_empty());
}
