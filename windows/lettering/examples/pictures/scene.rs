//! Made-up screens of which every text is known.

use screenshot_lettering::Frame;
use screenshot_translate::to_simplified;

use crate::canvas::Canvas;
use crate::{desktop, pages, programs};

/// The same text in all languages of the check. The simplified form of Chinese is made from the traditional one.
#[derive(Debug, Clone, Copy)]
pub struct Phrase {
    english: &'static str,
    japanese: &'static str,
    korean: &'static str,
    chinese: &'static str,
}

/// From which language into which.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    English,
    Japanese,
    Korean,
    Simplified,
    Back,
    Mixed,
}

/// What has to become of a text.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fate {
    Translated,
    /// An address, a number, code: no pixel of it may change.
    Kept,
    /// It is the same in both languages, so nobody can tell whether it was translated.
    Either,
}

/// A text that was drawn. Places are in pixels.
#[derive(Debug, Clone)]
pub struct Known {
    pub text: String,
    pub fate: Fate,
    /// Around the letters of each line.
    pub lines: Vec<Frame>,
    /// The middle of the first line as people see it: half way up its capital letters, or that of its characters.
    pub middle: f64,
    /// Of the font.
    pub size: f64,
    pub weight: f64,
    /// `0xRRGGBB`
    pub color: u32,
    pub is_centered: bool,
    /// What a translation must not leave: a button, a card, a cell.
    pub container: Frame,
}

pub struct Scene {
    pub name: &'static str,
    /// In points.
    pub size: (f64, f64),
    pub draw: fn(&mut Canvas<'_>),
}

/// All languages that a text can have here.
pub const LANGUAGES: [&str; 5] = ["en", "ja", "ko", "zh-Hans", "zh-Hant"];

impl Phrase {
    pub const fn new(
        english: &'static str,
        japanese: &'static str,
        korean: &'static str,
        chinese: &'static str,
    ) -> Self {
        Self { english, japanese, korean, chinese }
    }

    pub fn text(&self, language: &str) -> String {
        match language {
            "en" => self.english.to_owned(),
            "ja" => self.japanese.to_owned(),
            "ko" => self.korean.to_owned(),
            "zh-Hans" => to_simplified(self.chinese),
            _ => self.chinese.to_owned(),
        }
    }
}

impl Way {
    pub const ALL: [Self; 6] = [Self::English, Self::Japanese, Self::Korean, Self::Simplified, Self::Back, Self::Mixed];

    pub fn name(self) -> &'static str {
        match self {
            Self::English => "en -> zh-Hant",
            Self::Japanese => "ja -> zh-Hant",
            Self::Korean => "ko -> zh-Hant",
            Self::Simplified => "zh-Hans -> zh-Hant",
            Self::Back => "zh-Hant -> en",
            Self::Mixed => "mixed -> zh-Hant",
        }
    }

    /// For files.
    pub fn short_name(self) -> &'static str {
        match self {
            Self::English => "english",
            Self::Japanese => "japanese",
            Self::Korean => "korean",
            Self::Simplified => "simplified",
            Self::Back => "back",
            Self::Mixed => "mixed",
        }
    }

    pub fn target(self) -> &'static str {
        if self == Self::Back { "en" } else { "zh-Hant" }
    }

    /// The language of a text. In a mixed scene it is another one than that of the text before.
    pub fn source(self, number: usize) -> &'static str {
        match self {
            Self::English => "en",
            Self::Japanese => "ja",
            Self::Korean => "ko",
            Self::Simplified => "zh-Hans",
            Self::Back => "zh-Hant",
            Self::Mixed => LANGUAGES[number % 4],
        }
    }
}

impl Scene {
    /// For files, and for whoever wants to see only this one.
    pub fn short_name(&self) -> String {
        self.name.replace(' ', "-")
    }

    pub fn all() -> [Self; 10] {
        [
            pages::WEB,
            desktop::SETTINGS,
            pages::DOCUMENT,
            programs::CHAT,
            programs::EDITOR,
            desktop::MENU,
            desktop::TABLE,
            pages::CARDS,
            pages::PHOTO,
            desktop::TOOLBAR,
        ]
    }
}
