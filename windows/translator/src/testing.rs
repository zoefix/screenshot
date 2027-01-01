//! What the tests have in common: lines in which everybody can count where the letters are, a stand-in for whoever
//! writes translations, and a service that answers from memory.

mod notes;
mod paper;
mod service;

use screenshot_reading::{Area, BlockKind, Line, Picture, Reading, is_dense};
use screenshot_translation::{
    Entry, Glossary, ModelAccess, ModelChoice, ModelOptions, ModelProtocol, PageBlock, SecretPolicy, TranslateJob,
    TranslationPage,
};

pub use self::notes::Notes;
pub use self::paper::Paper;
pub use self::service::{FakeService, Question, Reply};

/// How high these lines are. Latin letters are half as wide, and all others as wide as that.
const HEIGHT: f32 = 30.0;

pub fn area(x: f32, y: f32, width: f32, height: f32) -> Area {
    Area { x, y, width, height }
}

pub fn line(text: &str, x: f32, y: f32) -> Line {
    let mut end = x;
    let letters = text.chars().map(|letter| {
        let start = end;
        end += if is_dense(letter) { HEIGHT } else { HEIGHT / 2.0 };
        (start, end)
    });
    let letters: Vec<(f32, f32)> = letters.collect();
    Line { text: text.to_owned(), area: area(x, y, end - x, HEIGHT), confidence: 1.0, letters }
}

/// One whose letters are in certain places: so many of them, and from where to where they go together.
pub fn line_at(text: &str, y: f32, height: f32, places: &[(usize, f32, f32)]) -> Line {
    let letters = places.iter().flat_map(|&(count, from, to)| {
        let edge =
            move |index: usize| if index == count { to } else { from + (to - from) * index as f32 / count as f32 };
        (0..count).map(move |index| (edge(index), edge(index + 1)))
    });
    let letters: Vec<(f32, f32)> = letters.collect();
    let (start, end) = (letters[0].0, letters[letters.len() - 1].1);
    Line { text: text.to_owned(), area: area(start, y, end - start, height), confidence: 1.0, letters }
}

/// On a page of 2000 by 1200 pixels, with two of them for each point.
pub fn reading(lines: Vec<Line>) -> Reading {
    Reading { width: 2000, height: 1200, scale: 2.0, lines, codes: Vec::new() }
}

/// White, with two pixels for each point.
pub fn picture(width: u32, height: u32) -> Picture {
    Picture::new(width, height, 2.0, vec![u8::MAX; (width * height * 4) as usize]).unwrap()
}

/// One below the other.
pub fn block(id: u32, text: &str, language: &str) -> PageBlock {
    let area = area(0.0, id as f32 * 40.0, 200.0, 30.0);
    PageBlock {
        id,
        kind: BlockKind::Paragraph,
        text: text.to_owned(),
        area,
        lines: vec![area],
        language: Some(language.to_owned()),
        is_kept: false,
        mark: None,
    }
}

pub fn glossary(entries: &[(&str, Option<&str>)]) -> Glossary {
    let entry = |&(word, translation): &(&str, Option<&str>)| Entry {
        word: word.to_owned(),
        translation: translation.map(str::to_owned),
    };
    entries.iter().map(entry).collect::<Vec<_>>().into()
}

/// The way to a model that speaks Chat Completions.
pub fn access(endpoint: &str) -> ModelAccess {
    ModelAccess {
        service: "custom".to_owned(),
        protocol: ModelProtocol::Chat,
        endpoint: endpoint.to_owned(),
        model: ModelChoice { id: "m".to_owned(), ..ModelChoice::default() },
        options: ModelOptions::default(),
        key: "sk-1".to_owned(),
    }
}

/// From English into traditional Chinese, and nobody is asked.
pub fn job(page: TranslationPage) -> TranslateJob {
    TranslateJob {
        scale: 2.0,
        target: "zh-Hant".to_owned(),
        second: "en".to_owned(),
        source: None,
        model: None,
        assistant: None,
        secrets: SecretPolicy::Ask,
        lettered: None,
        finished: Vec::new(),
        glossary: Glossary::default(),
        page: Some(page),
    }
}
