//! The program as the one that stays open uses it, without the process: a thread stands for it, and talks over pipes.

use std::io::{BufReader, PipeReader, PipeWriter, pipe};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

use screenshot_reading::Reading;
use screenshot_translation::{
    Assistant, AssistantChoice, ModelChoice, ModelProblem, Outcome, PageBlock, TranslationPage, TranslationProblem,
    hear,
};
use serde_json::json;

use super::*;
use crate::nearby::Nearby;
use crate::pretend::{Habits, Pretend};
use crate::testing::{Paper, access, block, job, line};

const QUESTION: &str = "Are you sure you want to delete this file?";

struct Client {
    input: PipeWriter,
    output: BufReader<PipeReader>,
}

impl Client {
    fn say(&mut self, request: &Request, pixels: &[u8]) {
        send(&mut self.input, request, pixels).unwrap();
    }

    /// The picture is 200 pixels high.
    fn translate(&mut self, id: u32, width: u32, job: TranslateJob) {
        let pixels = vec![u8::MAX; width as usize * 200 * 4];
        self.say(&Request::Translate { id, width, height: 200, job: job.into() }, &pixels);
    }

    /// What comes next, apart from signs of life.
    fn next(&mut self) -> Answer {
        loop {
            match hear(&mut self.output).unwrap().expect("it goes on") {
                (Answer::Busy { .. }, _) => {}
                (answer, _) => return answer,
            }
        }
    }

    /// Everything until the end of a request.
    fn rest(&mut self) -> Vec<Answer> {
        let mut all = Vec::new();
        loop {
            all.push(self.next());
            if matches!(all.last(), Some(Answer::Done { .. } | Answer::Failed { .. } | Answer::Checked { .. })) {
                return all;
            }
        }
    }
}

/// Reads the same in every picture, except for those of a pixel in width: nobody ever gets to their end.
fn read(picture: &Picture, go_on: GoOn<'_>) -> Result<Reading, Problem> {
    while picture.width() == 1 {
        go_on()?;
        thread::sleep(Duration::from_millis(1));
    }
    let lines = vec![line(QUESTION, 0.0, 10.0)];
    Ok(Reading { width: picture.width(), height: picture.height(), scale: 2.0, lines, codes: Vec::new() })
}

fn with(work: impl FnOnce(&mut Client)) -> io::Result<()> {
    with_reader(&read, work)
}

/// Returns how the service ends.
fn with_reader(read: Reader<'_>, work: impl FnOnce(&mut Client)) -> io::Result<()> {
    let ((their_input, input), (output, mut their_output)) = (pipe().unwrap(), pipe().unwrap());
    thread::scope(|scope| {
        let service = scope.spawn(move || {
            let paper = Paper::default();
            let tools = Tools { read, letterer: &paper, web: &Nearby, jpeg: &|_, _, _| None };
            serve(&mut BufReader::new(their_input), &mut their_output, &tools)
        });
        let mut client = Client { input, output: BufReader::new(output) };
        work(&mut client);
        // It may still have something to say.
        drop(client.input);
        while let Ok(Some(_)) = hear(&mut client.output) {}
        service.join().unwrap()
    })
}

/// Of a picture that nobody has looked at yet.
fn unread() -> TranslateJob {
    TranslateJob { page: None, ..job(TranslationPage::default()) }
}

fn known() -> TranslationPage {
    let block = PageBlock { language: None, ..block(1, "Save", "") };
    TranslationPage { blocks: vec![block], target: "zh-Hant".into(), ..TranslationPage::default() }
}

fn ends(answer: &Answer) -> Option<&Outcome> {
    if let Answer::Done { outcome, .. } = answer { Some(outcome) } else { None }
}

#[test]
fn reads_asks_and_writes() {
    let words = [(QUESTION.to_owned(), "要刪除這個檔案嗎？".to_owned())].into();
    let pretend = Pretend::start(0, Habits { words, ..Habits::default() }).unwrap();
    with(|client| {
        let model = Some(access(&pretend.endpoint()));
        client.translate(3, 800, TranslateJob { model, ..unread() });
        let answers = client.rest();
        let [Answer::Page { id: 3, page }, Answer::Refining { .. }, Answer::Lettered { blocks, .. }, done] =
            &answers[..]
        else {
            panic!("{answers:?}")
        };
        assert_eq!((page.blocks.len(), blocks[0].text.as_str()), (1, "要刪除這個檔案嗎？"));
        assert!(ends(done).is_some_and(|outcome| outcome.is_refined));
    })
    .unwrap();
}

#[test]
fn a_new_one_does_not_wait_for_one_that_nobody_needs() {
    with(|client| {
        client.translate(1, 1, unread());
        assert_eq!(hear(&mut client.output).unwrap().unwrap().0, Answer::Busy { id: 1 });
        // This one waits for its turn to read, and that one reads nothing.
        client.translate(2, 800, unread());
        client.translate(3, 800, job(known()));
        let answers = client.rest();
        assert!(answers.iter().all(|answer| matches!(answer, Answer::Page { id: 3, .. } | Answer::Done { id: 3, .. })));
        client.say(&Request::Stop { id: 1 }, &[]);
        let answers = [client.rest(), client.rest()].concat();
        assert!(answers.contains(&Answer::Failed { id: 1, problem: Problem::Stopped }));
        let problem = answers.iter().find_map(ends).and_then(|outcome| outcome.problem.clone());
        assert_eq!(problem, Some(TranslationProblem::NobodyToAsk));
        // Nobody minds any more.
        client.say(&Request::Stop { id: 2 }, &[]);
    })
    .unwrap();
}

#[test]
fn passes_on_what_an_assistant_says() {
    with(|client| {
        let assistant = AssistantChoice { assistant: Assistant::Codex, model: String::new(), effort: String::new() };
        client.translate(4, 800, TranslateJob { assistant: Some(assistant), ..job(known()) });
        assert!(matches!(client.next(), Answer::Page { .. }) && matches!(client.next(), Answer::Refining { .. }));
        let heard = |line: serde_json::Value| Request::Heard { id: 4, line: Some(line.to_string()) };
        client.say(&heard(json!({ "ready": { "model": "m", "sees": false } })), &[]);
        let Answer::Tell { id: 4, line } = client.next() else { panic!("there is a question") };
        assert!(line.contains("Save") && !line.contains('\n'));
        client.say(&heard(json!({ "say": r#"{"items":[{"id":1,"text":"儲存"}]}"# })), &[]);
        client.say(&heard(json!({ "end": true })), &[]);
        let answers = client.rest();
        assert!(matches!(&answers[0], Answer::Lettered { blocks, .. } if blocks[0].text == "儲存"));
        assert!(ends(&answers[1]).is_some_and(|outcome| outcome.is_refined));

        // One that ends without a word.
        let assistant = AssistantChoice { assistant: Assistant::Agy, model: String::new(), effort: String::new() };
        client.translate(5, 800, TranslateJob { assistant: Some(assistant), ..job(known()) });
        client.say(&Request::Heard { id: 5, line: None }, &[]);
        let answers = client.rest();
        let problem = ends(&answers[answers.len() - 1]).and_then(|outcome| outcome.model_problem);
        assert_eq!(problem, Some(ModelProblem::NoAnswer));
    })
    .unwrap();
}

#[test]
fn checks_a_service_and_writes_words_of_the_user() {
    let pretend = Pretend::start(0, Habits::default()).unwrap();
    with(|client| {
        let access = ModelAccess { model: ModelChoice::default(), ..access(&pretend.endpoint()) };
        client.say(&Request::Check { id: 6, access: access.into() }, &[]);
        let Answer::Checked { id: 6, check } = client.next() else { panic!("there is a list") };
        assert_eq!(check.models.iter().map(|model| model.id.as_str()).collect::<Vec<_>>(), ["pretend"]);

        let job = LetterJob { scale: 2.0, page: known(), texts: [(1, "存檔".to_owned())].into() };
        client.say(&Request::Letter { id: 7, width: 800, height: 200, job: job.into() }, &vec![0; 800 * 200 * 4]);
        let answers = client.rest();
        assert!(matches!(&answers[0], Answer::Lettered { id: 7, blocks, .. } if blocks[0].text == "存檔"));
        assert_eq!((answers.len(), ends(&answers[1])), (2, Some(&Outcome::default())));
    })
    .unwrap();
}

#[test]
fn what_cannot_be_fails() {
    with(|client| {
        client.translate(8, 800, TranslateJob { scale: f64::MAX, ..unread() });
        assert_eq!(client.next(), Answer::Failed { id: 8, problem: Problem::Picture });
        client.translate(9, 800, TranslateJob { target: "../x".into(), ..unread() });
        assert_eq!(client.next(), Answer::Failed { id: 9, problem: Problem::Failed });
        let access = access(&"x".repeat(9_000));
        client.say(&Request::Check { id: 10, access: access.into() }, &[]);
        assert_eq!(client.next(), Answer::Failed { id: 10, problem: Problem::Failed });
    })
    .unwrap();
    assert!(with(|client| client.input.write_all(b"hello\n").unwrap()).is_err());
}

#[test]
fn everything_ends_with_the_input() {
    let start = Instant::now();
    with(|client| {
        client.translate(1, 1, unread());
        assert_eq!(hear(&mut client.output).unwrap().unwrap().0, Answer::Busy { id: 1 });
    })
    .unwrap();
    assert!(start.elapsed() < Duration::from_secs(30));
}

/// Each of them would take all of the processor.
#[test]
fn only_one_picture_is_read_at_a_time() {
    let (now, most) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let slow: Reader<'_> = &|picture, go_on| {
        most.fetch_max(now.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
        thread::sleep(Duration::from_millis(30));
        now.fetch_sub(1, Ordering::SeqCst);
        read(picture, go_on)
    };
    with_reader(slow, |client| {
        (1..=4).for_each(|id| client.translate(id, 800, unread()));
        let answers: Vec<Answer> = (1..=4).flat_map(|_| client.rest()).collect();
        assert_eq!(answers.iter().filter_map(ends).count(), 4);
    })
    .unwrap();
    assert_eq!(most.load(Ordering::SeqCst), 1);
}
