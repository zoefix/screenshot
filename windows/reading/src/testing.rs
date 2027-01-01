//! Lines for tests, in which everybody can count where the letters are.

use crate::area::Area;
use crate::letters::is_dense;
use crate::reading::{Line, Reading};

/// How high these lines are. Latin letters are half as wide, all others as wide as that.
pub(crate) const HEIGHT: f32 = 20.0;

pub(crate) fn line(text: &str, x: f32, y: f32) -> Line {
    line_of(text, x, y, HEIGHT)
}

pub(crate) fn line_of(text: &str, x: f32, y: f32, height: f32) -> Line {
    let mut end = x;
    let letters = text.chars().map(|letter| {
        let start = end;
        end += if is_dense(letter) { height } else { height / 2.0 };
        (start, end)
    });
    let letters: Vec<(f32, f32)> = letters.collect();
    Line { text: text.to_owned(), area: Area { x, y, width: end - x, height }, confidence: 1.0, letters }
}

/// On a page of 2000 by 1200 pixels, with two of them for each point.
pub(crate) fn reading(lines: Vec<Line>) -> Reading {
    Reading { width: 2000, height: 1200, scale: 2.0, lines, codes: Vec::new() }
}
