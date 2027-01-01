//! Has one picture translated, by a process of its own as in the app.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::{Duration, Instant};

use screenshot_reading::Picture;
use screenshot_translation::{
    Answer, Glossary, ModelAccess, ModelChoice, ModelOptions, ModelProtocol, ModelTraits, SecretPolicy, TranslateJob,
    TranslationPage, Translator,
};

use crate::judge::{Atlas, Painted};
use crate::memory;

/// Nobody waits longer than this for the next word of the process.
const PATIENCE: Duration = Duration::from_secs(60);

/// What the process has said, and when.
pub struct Attempt {
    pub page: TranslationPage,
    /// By the identifier of the block. Better words of the same block take the place of the ones before.
    pub pieces: BTreeMap<u32, Painted>,
    /// Seconds until the text was known, from there to the first translations, and until the end.
    pub read: f64,
    pub first: f64,
    pub all: f64,
    /// In MB.
    pub memory: f64,
    /// What it could not do.
    pub problems: Vec<String>,
}

/// A service that needs no key, on a port of this computer.
fn access(port: u16) -> ModelAccess {
    let traits = ModelTraits { sees: Some(false), efforts: Some(Vec::new()), without: Vec::new() };
    ModelAccess {
        service: "lmstudio".into(),
        protocol: ModelProtocol::Chat,
        endpoint: format!("http://127.0.0.1:{port}/v1"),
        model: ModelChoice { id: "check".into(), name: "check".into(), traits },
        options: ModelOptions { sends_picture: false, ..ModelOptions::default() },
        key: String::new(),
    }
}

fn job(scale: f64, target: &str, port: u16) -> TranslateJob {
    TranslateJob {
        scale,
        target: target.into(),
        second: target.into(),
        source: None,
        model: Some(access(port)),
        assistant: None,
        secrets: SecretPolicy::Cover,
        lettered: None,
        finished: Vec::new(),
        glossary: Glossary::default(),
        page: None,
    }
}

impl Attempt {
    /// `reader` is the path of `screenshot-reader.exe`, and `port` that of the service.
    pub fn new(reader: &Path, picture: Picture, target: &str, port: u16) -> Result<Self, String> {
        let (sender, answers) = mpsc::channel();
        let scale = picture.scale();
        let translator = Translator::start_at(reader.to_owned(), move |said| {
            let _ = sender.send((Instant::now(), said));
        });
        let translator = translator.map_err(|error| format!("{} does not start: {error}", reader.display()))?;
        let start = Instant::now();
        translator.translate(Arc::new(picture), job(scale, target, port));

        let (mut page, mut pieces, mut problems) = (None, BTreeMap::new(), Vec::new());
        let (mut read, mut first) = (None, None);
        let end = loop {
            let (time, said) = answers.recv_timeout(PATIENCE).map_err(|error| match error {
                RecvTimeoutError::Timeout => "nothing was heard for a minute".to_owned(),
                RecvTimeoutError::Disconnected => "the process has ended".to_owned(),
            })?;
            let (answer, pixels) = said.ok_or("the process has ended")?;
            match answer {
                Answer::Page { page: found, .. } => (page, read) = (Some(*found), Some(time)),
                Answer::Lettered { width, blocks, .. } => {
                    first = first.or(Some(time));
                    let pixels = pixels.as_chunks::<4>().0.to_vec();
                    let atlas = Arc::new(Atlas { pixels, width: width as i32 });
                    pieces.extend(blocks.into_iter().map(|block| (block.id, Painted { atlas: atlas.clone(), block })));
                }
                Answer::Done { outcome, .. } => {
                    problems.extend(outcome.problem.map(|problem| format!("problem: {problem:?}")));
                    problems
                        .extend(outcome.model_problem.map(|problem| format!("problem of the service: {problem:?}")));
                    break time;
                }
                Answer::Failed { problem, .. } => return Err(format!("it has failed: {problem:?}")),
                _ => {}
            }
        };
        let (page, read) = page.zip(read).ok_or("there was no page")?;
        Ok(Self {
            page,
            pieces,
            read: (read - start).as_secs_f64(),
            first: first.map_or(0.0, |first| (first - read).as_secs_f64()),
            all: (end - start).as_secs_f64(),
            memory: memory::most_of_child(reader).unwrap_or_default(),
            problems,
        })
    }
}
