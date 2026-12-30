//! Which lines run on in the next one, because the page was not wide enough for the whole paragraph.

use std::iter;

use super::group::Group;
use super::marker;
use super::strip::Strip;
use crate::letters;

/// How far the next line of a column may be away, from center to center in font sizes.
const NEAREST: f64 = 0.8;
const FARTHEST: f64 = 2.2;

/// The widest space between the lines of a paragraph, compared to the narrowest one in the column.
const UNEVEN: f64 = 1.3;

/// Puts lines together that were one paragraph before the page broke them. Every other line stays on its own.
pub(super) fn groups(strips: Vec<Strip>) -> Vec<Group> {
    let below = successors(&strips);
    let mut is_first = vec![true; strips.len()];
    for &next in below.iter().flatten() {
        is_first[next] = false;
    }
    let mut strips: Vec<Option<Strip>> = strips.into_iter().map(Some).collect();
    let mut groups = Vec::new();
    for first in (0..strips.len()).filter(|&index| is_first[index]) {
        let indices = iter::successors(Some(first), |&index| below[index]);
        let column: Vec<Strip> = indices.filter_map(|index| strips[index].take()).collect();
        groups.extend(Column::new(column).paragraphs());
    }
    groups.sort_by(|a: &Group, b| a.top.total_cmp(&b.top));
    groups
}

/// The next line of the same column for each line, where there is no doubt which one that is.
fn successors(strips: &[Strip]) -> Vec<Option<usize>> {
    let above: Vec<Option<usize>> = (0..strips.len()).map(|index| nearest(strips, index, (0..index).rev())).collect();
    let below = |index: usize| {
        let next = nearest(strips, index, index + 1..strips.len())?;
        let (line, other) = (&strips[index], &strips[next]);
        let is_near = (other.start - line.start).abs() <= 4.5 * line.size || have_same_middle(line, other);
        (above[next] == Some(index) && line.is_alike(other) && is_near).then_some(next)
    };
    (0..strips.len()).map(below).collect()
}

/// The nearest one of `others`, which come in the order of their distance. None when two are equally near.
fn nearest(strips: &[Strip], index: usize, others: impl Iterator<Item = usize>) -> Option<usize> {
    let line = &strips[index];
    let distance = |other: usize| (strips[other].center() - line.center()).abs() / line.size;
    let is_over = |other: usize| line.start < strips[other].end && strips[other].start < line.end;
    let mut near = others
        .take_while(|&other| distance(other) <= FARTHEST)
        .filter(|&other| distance(other) >= NEAREST && is_over(other));
    let first = near.next()?;
    let has_rival = near.next().is_some_and(|second| distance(second) - distance(first) < 0.5);
    (!has_rival).then_some(first)
}

fn have_same_middle(line: &Strip, other: &Strip) -> bool {
    (line.start + line.end - other.start - other.end).abs() <= line.size
}

/// The start of a text up to where a page may break it: a word, or a single character of a script without spaces, with
/// the punctuation that stays with it.
fn first_piece(text: &str) -> &str {
    let (mut is_started, mut is_word) = (false, false);
    for (index, letter) in text.char_indices() {
        let may_break = is_started && !letters::is_closing(letter) && (!is_word || letters::is_unspaced(letter));
        if letter.is_whitespace() || may_break {
            return &text[..index];
        }
        if !is_started && !letters::is_opening(letter) {
            is_started = true;
            is_word = !letters::is_unspaced(letter);
        }
    }
    text
}

/// Whether a line cannot be the end of a text, or the next one cannot be the start of another.
fn is_open(line: &str, next: &str) -> bool {
    let has_words = line.split_whitespace().count() > 2;
    line.ends_with(|letter: char| letters::is_opening(letter) || ",、，-‐&".contains(letter))
        || next.starts_with(|letter: char| letters::is_closing(letter) && !letter.is_ascii())
        || (next.starts_with(char::is_lowercase) && has_words && !letters::ends_sentence(line))
}

/// Whether a line starts like the middle of a text rather than like the title of something.
fn is_running(line: &str) -> bool {
    let is_beginning = line.starts_with(|letter: char| letter.is_uppercase() || letter.is_ascii_digit());
    !is_beginning || !line.contains(char::is_lowercase)
}

/// Lines below each other, from top to bottom.
struct Column {
    strips: Vec<Strip>,
    /// The font size.
    size: f64,
    /// The smallest distance from one line to the next.
    step: f64,
    /// Where the longest line ends.
    edge: f64,
    is_centered: bool,
    /// Whether most letters are as wide as the font size, so that a few of them make a sentence.
    is_dense: bool,
    is_code: bool,
}

impl Column {
    fn new(strips: Vec<Strip>) -> Self {
        let steps = strips.windows(2).map(|pair| pair[1].center() - pair[0].center());
        let all: usize = strips.iter().map(|strip| strip.text.chars().count()).sum();
        let is_wide = |letter: &char| letters::is_ideographic(*letter) || letters::is_hangul(*letter);
        let wide: usize = strips.iter().map(|strip| strip.text.chars().filter(is_wide).count()).sum();
        let code = strips.iter().filter(|strip| letters::is_code(&strip.text)).count();
        Self {
            size: strips.iter().map(|strip| strip.size).sum::<f64>() / strips.len() as f64,
            step: steps.fold(f64::INFINITY, f64::min),
            edge: strips.iter().map(|strip| strip.end).fold(f64::NEG_INFINITY, f64::max),
            is_centered: strips.iter().all(|strip| have_same_middle(&strips[0], strip)),
            is_dense: 2 * wide >= all,
            is_code: 2 * code >= strips.len(),
            strips,
        }
    }

    fn paragraphs(mut self) -> Vec<Group> {
        let is_filled = self.is_filled();
        let mut beginnings = vec![0];
        for index in 1..self.strips.len() {
            let is_first = beginnings.last() == Some(&(index - 1));
            if !self.goes_on(index - 1, is_first, is_filled) {
                beginnings.push(index);
            }
        }
        beginnings.into_iter().rev().map(|index| Group::new(self.strips.split_off(index))).collect()
    }

    /// Whether a line goes on in the next one. `is_first` says that a paragraph begins with it.
    fn goes_on(&self, index: usize, is_first: bool, is_filled: bool) -> bool {
        let (line, next) = (&self.strips[index], &self.strips[index + 1]);
        let is_item = marker::length(&next.text).is_some();
        let is_program = letters::is_program(&line.text) || letters::is_program(&next.text);
        if self.is_code || is_program || is_item || !self.is_full(index) || !self.is_in_place(index, is_first) {
            return false;
        }
        if is_open(&line.text, &next.text) {
            return true;
        }
        let length = line.length() / self.size;
        if is_filled {
            return length >= 8.0;
        }
        // Of two lines the longer one always seems to reach the edge, so it has to look like an unfinished sentence.
        let least = if self.is_dense { 10.0 } else { 18.0 };
        let is_close = self.strips.len() == 2 && self.step <= 1.75 * self.size;
        is_close && length >= least && !letters::ends_sentence(&line.text)
    }

    /// Whether the start of the next line would not have fit on the line anymore.
    fn is_full(&self, index: usize) -> bool {
        let (line, next) = (&self.strips[index], &self.strips[index + 1]);
        let step = next.center() - line.center();
        let needs_space = !line.text.ends_with(letters::is_unspaced) && !next.text.starts_with(letters::is_unspaced);
        let need = letters::measure(first_piece(&next.text)) + if needs_space { 0.5 } else { 0.25 };
        step <= UNEVEN * self.step && step <= 2.0 * self.size && self.edge - line.end < need * self.size
    }

    /// Whether the next line starts where this one would go on.
    fn is_in_place(&self, index: usize, is_first: bool) -> bool {
        let (line, next) = (&self.strips[index], &self.strips[index + 1]);
        let offset = (next.start - line.start) / self.size;
        if offset.abs() <= 0.6 || self.is_centered {
            return true;
        }
        // The first line of a paragraph may be indented, and an item goes on beside its bullet.
        let is_item = marker::length(&line.text).is_some();
        is_first && if is_item { (0.0..=3.5).contains(&offset) } else { (-4.5..=0.0).contains(&offset) }
    }

    /// Whether so many lines reach the edge that it has to be the one of the page.
    fn is_filled(&self) -> bool {
        let full: Vec<usize> = (1..self.strips.len()).filter(|&next| self.is_full(next - 1)).collect();
        let is_text = full.iter().any(|&next| is_running(&self.strips[next].text));
        full.len() > 1 && 5 * full.len() >= 2 * (self.strips.len() - 1) && is_text
    }
}
