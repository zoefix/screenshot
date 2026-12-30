//! Lines in the direction their text runs.

use super::{PlacedLine, marker};
use crate::letters;

/// Numbers beyond this come from no picture.
const FARTHEST: f64 = 1e9;

/// The widest gap inside of a line, and between a bullet or a number and its item, in font sizes.
const GAP: f64 = 0.7;
const MARKER_GAP: f64 = 2.5;

/// From this length on, in font sizes, the width of a line tells more about its size than its height does.
const LONG: f64 = 8.0;

/// A line as the eye follows it, whichever way its text runs: from `start` to `end`, and the next one is below.
#[derive(Debug, Clone)]
pub(super) struct Strip {
    /// Which lines of the input it is made of: more than one when they were read in parts.
    pub parts: Vec<usize>,
    pub text: String,
    pub start: f64,
    pub end: f64,
    pub top: f64,
    pub bottom: f64,
    /// The size of the font, as far as it can be told.
    pub size: f64,
}

impl Strip {
    pub(super) fn center(&self) -> f64 {
        (self.top + self.bottom) / 2.0
    }

    pub(super) fn length(&self) -> f64 {
        self.end - self.start
    }

    /// Whether the font size is the same but for the errors of measuring it, which are small in sentences: the note below a
    /// setting is only a little smaller than its name. A key or an address may have more wide letters in one line than in
    /// the next.
    pub(super) fn is_alike(&self, other: &Self) -> bool {
        let is_key = |word: &str| {
            word.len() > 12 && word.contains(|letter: char| letter.is_ascii_digit())
                || word.chars().skip(1).filter(char::is_ascii_uppercase).count() > 5
        };
        let is_sentence = |strip: &Self| {
            letters::measure(&strip.text) >= LONG
                && strip.text.contains(|letter| letter == ' ' || letters::is_ideographic(letter))
                && !strip.text.split_whitespace().any(is_key)
        };
        let most = if is_sentence(self) && is_sentence(other) { 1.12 } else { 1.2 };
        self.size.max(other.size) <= most * self.size.min(other.size)
    }

    /// Whether both share more than half of the lower one's height, as texts on the same line do.
    pub(super) fn is_level(&self, other: &Self) -> bool {
        let common = self.bottom.min(other.bottom) - self.top.max(other.top);
        2.0 * common > (self.bottom - self.top).min(other.bottom - other.top)
    }

    /// Whether `next` goes on in the same line where this one ends.
    fn leads_to(&self, next: &Self) -> bool {
        let gap = (next.start - self.end) / next.size;
        let is_near = if marker::is_alone(&self.text) {
            (-GAP..=MARKER_GAP).contains(&gap)
        } else {
            (-GAP / 2.0..=GAP).contains(&gap) && self.is_alike(next)
        };
        is_near && self.is_level(next)
    }

    fn append(&mut self, next: Self) {
        let is_dense = self.text.ends_with(letters::is_ideographic) && next.text.starts_with(letters::is_ideographic);
        let is_apart = next.start - self.end > next.size * if is_dense { 0.5 } else { 0.15 };
        if letters::measure(&next.text) > letters::measure(&self.text) {
            self.size = next.size;
        }
        if is_apart {
            self.text.push(' ');
        }
        self.text.push_str(&next.text);
        self.parts.extend(next.parts);
        self.end = self.end.max(next.end);
        self.top = self.top.min(next.top);
        self.bottom = self.bottom.max(next.bottom);
    }
}

/// Leaves out lines without text and lines that are nowhere, and puts together what was read in parts. From top to
/// bottom.
pub(super) fn strips(lines: &[PlacedLine]) -> Vec<Strip> {
    let usable: Vec<(usize, &PlacedLine)> = lines.iter().enumerate().filter(|(_, line)| is_usable(line)).collect();
    let direction = Direction::of(&usable);
    let mut parts: Vec<Strip> = usable.into_iter().map(|(index, line)| direction.strip(index, line)).collect();
    parts.sort_by(|a, b| a.start.total_cmp(&b.start));

    let mut strips: Vec<Strip> = Vec::new();
    for part in parts {
        match strips.iter().rposition(|strip| strip.leads_to(&part)) {
            Some(index) => strips[index].append(part),
            None => strips.push(part),
        }
    }
    strips.sort_by(|a, b| a.center().total_cmp(&b.center()));
    strips
}

/// The font size that most of the text has. None when there is no text.
pub(super) fn body_size(strips: &[Strip]) -> Option<f64> {
    let mut sizes: Vec<(f64, f64)> = strips.iter().map(|strip| (strip.size, letters::measure(&strip.text))).collect();
    sizes.sort_by(|a, b| a.0.total_cmp(&b.0));
    let half = sizes.iter().map(|size| size.1).sum::<f64>() / 2.0;
    let mut covered = 0.0;
    let middle = sizes.iter().position(|size| {
        covered += size.1;
        covered >= half
    });
    middle.map(|index| sizes[index].0)
}

fn is_usable(line: &PlacedLine) -> bool {
    let is_placed = [line.x, line.y, line.width, line.height].iter().all(|number| number.abs() <= FARTHEST);
    is_placed && line.width > 0.0 && line.height > 0.0 && !line.text.trim().is_empty()
}

/// Which way most of the text runs.
#[derive(Debug, Clone, Copy)]
enum Direction {
    LeftToRight,
    RightToLeft,
    /// Chinese and Japanese in columns, which follow each other from right to left.
    TopToBottom,
}

impl Direction {
    fn of(lines: &[(usize, &PlacedLine)]) -> Self {
        let (mut all, mut upright, mut leftward) = (0, 0, 0);
        for (_, line) in lines {
            let count = line.text.trim().chars().count();
            all += count;
            if count > 2 && line.height > 1.5 * line.width {
                upright += count;
            }
            leftward += line.text.chars().filter(|&letter| letters::is_right_to_left(letter)).count();
        }
        if 2 * upright > all {
            Self::TopToBottom
        } else if 2 * leftward > all {
            Self::RightToLeft
        } else {
            Self::LeftToRight
        }
    }

    fn strip(self, index: usize, line: &PlacedLine) -> Strip {
        let text = line.text.trim().to_owned();
        let (start, top, length, height) = match self {
            Self::LeftToRight => (line.x, line.y, line.width, line.height),
            Self::RightToLeft => (-(line.x + line.width), line.y, line.width, line.height),
            Self::TopToBottom => (line.y, -(line.x + line.width), line.height, line.width),
        };
        // The width of a line follows from its text, while its height also depends on which letters happen to be in it.
        // The box around a long one is sometimes much too high, but its width is still right.
        let measure = letters::measure(&text);
        let highest = if measure >= LONG { 1.7 } else { 1.25 };
        let size = (length / measure).clamp(height / highest, height / 0.85);
        Strip { parts: vec![index], text, start, end: start + length, top, bottom: top + height, size }
    }
}
