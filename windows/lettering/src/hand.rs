//! A language in the fonts of the system: how high its letters are, and what the core makes of them.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, OnceLock};

use screenshot_image::{Pixel, TextLook};

use crate::fonts::{Cluster, Family, Font, Fonts, Piece, Strip};
use crate::languages;
use crate::reference::{Key, Kind, Reference};
use crate::waiting::held;

/// Letters are measured at this size, in points. At all others they have the same proportions.
const SIZE: f64 = 16.0;

/// How high letters are compared with the size of their font. These are the numbers of Segoe UI, for a system that says
/// nothing about its fonts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Proportions {
    pub capitals: f64,
    /// High small letters, such as "l".
    pub ascenders: f64,
    /// Most characters of Chinese, Japanese and Korean.
    pub characters: f64,
    /// How far the middle of a line is above what its letters stand on. It is the same for all texts in a language, so
    /// that neighbors stand on one line whatever their letters are.
    pub rise: f64,
}

#[derive(Debug)]
pub(crate) struct Hand {
    fonts: Arc<dyn Fonts>,
    language: String,
    /// Chinese, Japanese or Korean.
    pub is_dense: bool,
    /// Lines begin on the right.
    pub is_leftward: bool,
    interface: OnceLock<Proportions>,
    code: OnceLock<Proportions>,
    lean: OnceLock<f64>,
    references: Mutex<HashMap<Key, Option<Reference>>>,
}

impl Hand {
    /// `language` is a BCP 47 tag.
    pub fn new(fonts: Arc<dyn Fonts>, language: &str) -> Self {
        Self {
            fonts,
            language: language.to_owned(),
            is_dense: languages::is_dense_language(language),
            is_leftward: languages::is_leftward(language),
            interface: OnceLock::new(),
            code: OnceLock::new(),
            lean: OnceLock::new(),
            references: Mutex::default(),
        }
    }

    pub fn language(&self) -> &str {
        &self.language
    }

    pub fn clusters(&self, text: &str, font: &Font) -> Option<Vec<Cluster>> {
        self.fonts.clusters(text, &self.language, font)
    }

    pub fn strip(&self, text: &str, font: &Font) -> Option<Strip> {
        self.fonts.strip(text, &self.language, font)
    }

    pub fn heights(&self, text: &str, font: &Font) -> Vec<(f64, f64)> {
        self.fonts.heights(text, &self.language, font)
    }

    pub fn draw(&self, size: (u32, u32), pieces: &[Piece<'_>]) -> Option<Vec<Pixel>> {
        self.fonts.draw(size, &self.language, pieces)
    }

    pub fn proportions(&self, family: Family) -> &Proportions {
        let known = if family == Family::Code { &self.code } else { &self.interface };
        known.get_or_init(|| self.measured(family))
    }

    fn measured(&self, family: Family) -> Proportions {
        let font = Font::new(family, SIZE);
        let ink = |text: &str| self.strip(text, &font).and_then(|strip| strip.ink);
        let height = |text: &str, usual: f64| ink(text).map_or(usual, |ink| -ink.top / SIZE);
        let capitals = height("H", 0.7);
        let character = if self.is_dense { ink(languages::character(&self.language)) } else { None };
        Proportions {
            capitals,
            ascenders: height("l", 0.74),
            characters: character.map_or(0.91, |ink| ink.height() / SIZE),
            rise: match character {
                Some(ink) => -ink.middle_y() / SIZE,
                None if self.is_dense => 0.33,
                None => capitals / 2.0,
            },
        }
    }

    /// The same as `rise` in a column: how far the middle of its characters is to the right of what they stand on.
    /// Every system has its own idea of where that is, so it is measured.
    pub fn lean(&self) -> f64 {
        *self.lean.get_or_init(|| {
            let sign = if self.is_dense { languages::character(&self.language) } else { "H" };
            let font = Font { is_vertical: true, ..Font::new(Family::Interface, SIZE) };
            let ink = self.strip(sign, &font).and_then(|strip| strip.ink);
            ink.map_or(0.0, |ink| ink.middle_x() / SIZE)
        })
    }

    /// Letters of this system that look like these, and what the core finds in them. None when that makes no sense.
    /// `size` is that of their font in points, and `scale` the number of pixels per point.
    pub fn reference(&self, look: &TextLook, family: Family, kind: Kind, size: f64, scale: f64) -> Option<Reference> {
        let key = Key::new(look, family, kind, size, scale);
        if let Some(known) = held(&self.references).get(&key) {
            return *known;
        }
        // Two threads may do this at the same time, which is no more work than to wait for each other.
        let found = Reference::new(self, &key);
        held(&self.references).insert(key, found);
        found
    }
}

/// The languages that were needed so far. What is known about one of them is good for every page.
#[derive(Debug)]
pub(crate) struct Hands {
    fonts: Arc<dyn Fonts>,
    known: Mutex<BTreeMap<String, Arc<Hand>>>,
}

impl Hands {
    pub fn new(fonts: Arc<dyn Fonts>) -> Self {
        Self { fonts, known: Mutex::default() }
    }

    pub fn of(&self, language: &str) -> Arc<Hand> {
        let mut known = held(&self.known);
        if let Some(hand) = known.get(language) {
            return hand.clone();
        }
        let hand = Arc::new(Hand::new(self.fonts.clone(), language));
        known.insert(language.to_owned(), hand.clone());
        hand
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stand_in::{self, hand};

    #[test]
    fn letters_have_the_proportions_of_their_font() {
        let english = hand("en");
        let found = english.proportions(Family::Interface);
        assert!((found.capitals - 0.7).abs() < 1e-9 && (found.ascenders - 0.74).abs() < 1e-9, "{found:?}");
        assert!((found.rise - 0.35).abs() < 1e-9, "{found:?}");
        let chinese = hand("zh-Hant");
        let found = chinese.proportions(Family::Interface);
        assert!((found.characters - 0.912).abs() < 1e-3 && (found.rise - 0.3245).abs() < 1e-3, "{found:?}");
        assert!(chinese.lean().abs() < 1e-3 && english.lean().abs() < 1e-3);
    }

    #[test]
    fn a_language_is_only_made_once() {
        let hands = Hands::new(stand_in::fonts());
        let hand = hands.of("ja");
        assert!(Arc::ptr_eq(&hand, &hands.of("ja")) && !Arc::ptr_eq(&hand, &hands.of("en")));
        assert!(hand.is_dense && !hand.is_leftward && hands.of("ar").is_leftward);
        assert_eq!(hand.language(), "ja");
    }
}
