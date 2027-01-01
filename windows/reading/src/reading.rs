//! What was found in a picture.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::area::Area;
use crate::reader::limits;

/// No page has more, however small its letters are.
const MOST_LINES: usize = 200_000;
const MOST_CODES: usize = 1_000;

/// All lines and codes of a picture.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reading {
    /// Of the picture, in pixels.
    pub width: u32,
    pub height: u32,
    /// Pixels per point.
    pub scale: f64,
    /// From top to bottom.
    pub lines: Vec<Line>,
    /// QR codes first, and then from top to bottom.
    pub codes: Vec<Code>,
}

/// A line of text, from left to right.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Line {
    pub text: String,
    pub area: Area,
    /// How sure the model was, from 0 to 1.
    pub confidence: f32,
    /// Where each character of the text begins and ends, spaces included, in pixels from the left edge of the picture.
    pub letters: Vec<(f32, f32)>,
}

/// A QR code or a bar code.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Code {
    pub text: String,
    pub is_qr: bool,
    pub area: Area,
}

/// Why there is no text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Problem {
    /// The picture is empty, or too large.
    Picture,
    Failed,
    /// Nothing was heard for too long.
    Late,
    /// Nobody waits any more.
    Stopped,
}

// What is written in a picture does not belong in a log, so none of these shows it.

impl fmt::Debug for Reading {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { width, height, lines, codes, .. } = self;
        write!(formatter, "Reading({width} x {height}, {} lines, {} codes)", lines.len(), codes.len())
    }
}

impl fmt::Debug for Line {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Line({} letters in {:?})", self.letters.len(), self.area)
    }
}

impl fmt::Debug for Code {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Code(QR: {}, {:?})", self.is_qr, self.area)
    }
}

impl Reading {
    /// Whether everything fits together. It comes from a process that looks at pictures from anywhere.
    pub(crate) fn is_sound(&self) -> bool {
        limits::length(self.width, self.height).is_some()
            && limits::SCALES.contains(&self.scale)
            && self.lines.len() <= MOST_LINES
            && self.codes.len() <= MOST_CODES
            && self.lines.iter().all(|line| line.is_sound(self.width, self.height))
            && self.codes.iter().all(|code| code.is_sound(self.width, self.height))
    }

    /// Without what nobody could use. A line that makes no sense must not take all others with it.
    pub(crate) fn tidied(mut self) -> Self {
        let (width, height) = (self.width, self.height);
        self.lines.retain(|line| line.is_sound(width, height));
        self.codes.retain(|code| code.is_sound(width, height));
        self
    }
}

impl Code {
    fn is_sound(&self, width: u32, height: u32) -> bool {
        !self.text.is_empty() && self.area.is_within(width, height)
    }
}

impl Line {
    fn is_sound(&self, width: u32, height: u32) -> bool {
        let is_placed = |&(from, to): &(f32, f32)| from >= -1.0 && from <= to && to <= width as f32 + 1.0;
        !self.text.is_empty()
            && self.text.chars().count() == self.letters.len()
            && self.area.is_within(width, height)
            && self.letters.iter().all(is_placed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{line, reading};

    #[test]
    fn nobody_finds_the_text_in_a_log() {
        let code = Code { text: "secret".into(), ..Code::default() };
        let found = Reading { codes: vec![code.clone()], ..reading(vec![line("secret words", 0.0, 0.0)]) };
        for text in [format!("{found:?}"), format!("{:?}", found.lines), format!("{code:?}")] {
            assert!(!text.contains("secret"), "{text}");
        }
    }

    #[test]
    fn a_strange_line_goes_alone() {
        let mut strange = line("behind the edge", 0.0, 0.0);
        strange.letters[14] = (9.0, 8.0);
        let found = Reading { codes: vec![Code::default()], ..reading(vec![line("good", 0.0, 0.0), strange]) };
        assert!(!found.is_sound());
        let tidied = found.tidied();
        assert!(tidied.is_sound() && tidied.codes.is_empty());
        assert_eq!(tidied.lines.iter().map(|line| line.text.as_str()).collect::<Vec<_>>(), ["good"]);
    }

    #[test]
    fn arrives_as_it_was_sent() {
        let code = Code { text: "https://example.com".into(), is_qr: true, area: Area::default() };
        let found = Reading { codes: vec![code], ..reading(vec![line("設定 Aa", 3.5, 7.25)]) };
        let text = serde_json::to_string(&found).unwrap();
        assert!(text.contains(r#""isQr":true"#) && text.contains(r#""confidence""#));
        assert_eq!(serde_json::from_str::<Reading>(&text).unwrap(), found);
        assert!(found.is_sound());
    }

    #[test]
    fn notices_what_cannot_be() {
        let good = reading(vec![line("some words", 10.0, 10.0)]);
        assert!(good.is_sound());
        let change = |change: fn(&mut Reading)| {
            let mut bad = good.clone();
            change(&mut bad);
            bad.is_sound()
        };
        assert!(!change(|bad| bad.width = 0));
        assert!(!change(|bad| bad.scale = f64::NAN));
        assert!(!change(|bad| bad.lines[0].letters.truncate(3)));
        assert!(!change(|bad| bad.lines[0].letters[0] = (20.0, 10.0)));
        assert!(!change(|bad| bad.lines[0].letters[9].1 = 1e9));
        assert!(!change(|bad| bad.lines[0].area.y = -40.0));
        assert!(!change(|bad| bad.codes.push(Code::default())));
    }
}
