//! The program as the app uses it for a translation: a process of its own, which asks a service. This one is on this
//! computer, and only pretends to have a model.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use screenshot_reading::{Area, BlockKind, Picture, Problem};
use screenshot_settings::Settings;
use screenshot_translation::{
    Answer, Glossary, ModelAccess, ModelChoice, ModelOptions, ModelProblem, ModelProtocol, ModelService, Outcome,
    PageBlock, SecretPolicy, TranslateJob, TranslationPage, TranslationProblem, Translator,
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

/// Over the internet, out of the confinement of the program, and with a key that nobody has ever got.
#[test]
#[ignore = "needs the internet"]
fn every_service_notices_a_wrong_key() {
    let (translator, answers) = start();
    let mut others = Vec::new();
    for country in ["TW", "CN"] {
        for service in ModelService::all().filter(|service| service.needs_key()) {
            let access = ModelAccess::from_settings(service, &Settings::default(), country);
            let endpoint = access.endpoint.clone();
            translator.check(ModelAccess { key: "sk-00000000000000000000000000000000".into(), ..access });
            let answer = next(&answers);
            println!("{endpoint}: {answer:?}");
            if !matches!(&answer, Answer::Checked { check, .. } if check.problem == Some(ModelProblem::BadKey)) {
                others.push((endpoint, answer));
            }
        }
    }
    assert!(others.is_empty(), "{others:#?}");
}

/// What a real model makes of it. Its name is in `TRY_MODEL`, such as `gemma3:1b`, and Ollama has it on this computer.
#[test]
#[ignore = "needs Ollama and a model"]
fn a_model_on_this_computer_translates() {
    let name = std::env::var("TRY_MODEL").expect("the name of a model");
    let (translator, answers) = start();
    let next = || answers.recv_timeout(Duration::from_secs(900)).expect("an answer");
    let service = ModelService::named("ollama").unwrap();
    let access = ModelAccess::from_settings(service, &Settings::default(), "TW");
    translator.check(access.clone());
    let Answer::Checked { check, .. } = next() else { panic!("there is a list") };
    let model = check.models.into_iter().find(|model| model.id == name).expect("Ollama has this model");

    let texts = ["Save", "Open the file", "Are you sure you want to delete this file?"];
    let blocks = texts.iter().zip(1..).map(|(text, id)| {
        let area = Area { x: 40.0, y: 40.0 * id as f32, width: 300.0, height: 32.0 };
        PageBlock {
            id,
            text: (*text).into(),
            area,
            lines: vec![area],
            kind: BlockKind::Button,
            ..page().blocks.remove(0)
        }
    });
    let page = TranslationPage { blocks: blocks.collect(), source: Some("en".into()), ..page() };
    let id = translator.translate(picture(), job(Some(page), Some(ModelAccess { model, ..access })));
    let mut found = Vec::new();
    let outcome = loop {
        match next() {
            Answer::Lettered { blocks, .. } => found.extend(blocks.into_iter().map(|block| block.text)),
            Answer::Done { id: done, outcome } if done == id => break outcome,
            other => println!("{other:?}"),
        }
    };
    println!("{found:?}, {outcome:?}");
    assert!(outcome.is_refined && outcome.problem.is_none());
    let is_chinese = |text: &String| text.contains(|letter| ('\u{4E00}'..='\u{9FFF}').contains(&letter));
    assert!(found.len() == texts.len() && found.iter().all(is_chinese));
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
