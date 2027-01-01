//! The program as the app uses it for a translation: a process of its own, which asks a service. This one is on this
//! computer, and only pretends to have a model.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use screenshot_reading::{Area, BlockKind, Picture, Problem};
use screenshot_translation::{
    Answer, Glossary, ModelAccess, ModelChoice, ModelOptions, ModelProtocol, Outcome, PageBlock, SecretPolicy,
    TranslateJob, TranslationPage, TranslationProblem, Translator,
};
use screenshot_translator::pretend::{Habits, Pretend};

/// Next to this test when it runs on another computer than the one that has built it.
fn program() -> PathBuf {
    let built = PathBuf::from(env!("CARGO_BIN_EXE_screenshot-reader"));
    if built.is_file() { built } else { std::env::current_exe().unwrap().with_file_name(built.file_name().unwrap()) }
}

/// Everything that the program says, apart from signs of life.
fn start() -> (Translator, Receiver<Answer>) {
    let (sender, answers) = mpsc::channel();
    let translator = Translator::start_at(program(), move |said| {
        if let Some((answer, _)) = said.filter(|(answer, _)| !matches!(answer, Answer::Busy { .. })) {
            let _ = sender.send(answer);
        }
    });
    (translator.unwrap(), answers)
}

fn next(answers: &Receiver<Answer>) -> Answer {
    answers.recv_timeout(Duration::from_secs(120)).expect("an answer")
}

/// White, with a dark bar for each letter of a word.
fn picture() -> Arc<Picture> {
    let (width, height) = (400_u32, 200_u32);
    let is_dark = |x: u32, y: u32| (40..120).contains(&x) && (80..104).contains(&y) && x % 20 < 8;
    let color = |index: u32| if is_dark(index % width, index / width) { [30, 30, 30, 255] } else { [255; 4] };
    Arc::new(Picture::new(width, height, 2.0, (0..width * height).flat_map(color).collect()).unwrap())
}

/// Somebody has read the picture already, so nobody needs the models for it.
fn page() -> TranslationPage {
    let area = Area { x: 40.0, y: 76.0, width: 68.0, height: 32.0 };
    let block = PageBlock {
        id: 1,
        kind: BlockKind::Button,
        text: "Save".into(),
        area,
        lines: vec![area],
        language: None,
        is_kept: false,
        mark: None,
    };
    TranslationPage { blocks: vec![block], target: "zh-Hant".into(), ..TranslationPage::default() }
}

fn access(pretend: &Pretend, model: &str) -> ModelAccess {
    ModelAccess {
        service: "custom".into(),
        protocol: ModelProtocol::Chat,
        endpoint: pretend.endpoint(),
        model: ModelChoice { id: model.into(), ..ModelChoice::default() },
        options: ModelOptions::default(),
        key: String::new(),
    }
}

fn job(page: Option<TranslationPage>, model: Option<ModelAccess>) -> TranslateJob {
    TranslateJob {
        scale: 2.0,
        target: "zh-Hant".into(),
        second: "en".into(),
        source: None,
        model,
        assistant: None,
        secrets: SecretPolicy::Ask,
        lettered: None,
        finished: Vec::new(),
        glossary: Glossary::default(),
        page,
    }
}

#[test]
fn has_a_picture_translated() {
    let words = [("Save".to_owned(), "儲存".to_owned())].into();
    let pretend = Pretend::start(0, Habits { words, ..Habits::default() }).unwrap();
    let (translator, answers) = start();
    let id = translator.translate(picture(), job(Some(page()), Some(access(&pretend, "m"))));
    assert!(matches!(next(&answers), Answer::Page { .. }));
    assert_eq!(next(&answers), Answer::Refining { id });
    let Answer::Lettered { blocks, .. } = next(&answers) else { panic!("there is a translation") };
    assert_eq!(blocks.iter().map(|block| block.text.as_str()).collect::<Vec<_>>(), ["儲存"]);
    assert_eq!(next(&answers), Answer::Done { id, outcome: Outcome { is_refined: true, ..Outcome::default() } });
    // Windows makes a smaller file of the picture.
    let format = if cfg!(windows) { "data:image/jpeg;base64," } else { "data:image/png;base64," };
    assert!(pretend.questions()[0].contains(format));
}

#[test]
fn finds_the_models_of_a_service() {
    let pretend = Pretend::start(0, Habits::default()).unwrap();
    let (translator, answers) = start();
    translator.check(access(&pretend, ""));
    let Answer::Checked { check, .. } = next(&answers) else { panic!("there is a list") };
    assert_eq!(check.models.iter().map(|model| model.id.as_str()).collect::<Vec<_>>(), ["pretend"]);
}

/// Without the models next to the program, there is only its refusal to look at.
#[test]
fn reads_a_picture_first() {
    let (translator, answers) = start();
    let white = Picture::new(640, 200, 1.0, vec![255; 640 * 200 * 4]).unwrap();
    let id = translator.translate(white.into(), TranslateJob { scale: 1.0, ..job(None, None) });
    if program().with_file_name("Models").exists() {
        let Answer::Page { page, .. } = next(&answers) else { panic!("there is a page") };
        assert!(page.blocks.is_empty());
        let outcome = Outcome { problem: Some(TranslationProblem::NoText), ..Outcome::default() };
        assert_eq!(next(&answers), Answer::Done { id, outcome });
    } else {
        assert_eq!(next(&answers), Answer::Failed { id, problem: Problem::Failed });
    }
}
