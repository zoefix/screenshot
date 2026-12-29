//! Lines that belong together.

use super::strip::Strip;
use super::{ArrangedBlock, BlockKind, CellPlace, join, marker};
use crate::letters;

/// The widest distance between the lines of an address or a listing, from center to center in font sizes.
const TIGHT: f64 = 1.55;

/// A paragraph, or several lines that are close to each other. Never empty.
#[derive(Debug, Clone)]
pub(super) struct Group {
    pub strips: Vec<Strip>,
    /// The lines are separate ones, such as those of an address, and do not run on in the next one.
    is_listing: bool,
    /// Where the group is when it belongs to a table.
    pub cell: Option<CellPlace>,
    pub start: f64,
    pub end: f64,
    pub top: f64,
    pub bottom: f64,
    /// The font size.
    pub size: f64,
}

impl Group {
    pub(super) fn new(strips: Vec<Strip>) -> Self {
        let least = |value: fn(&Strip) -> f64| strips.iter().map(value).fold(f64::INFINITY, f64::min);
        let greatest = |value: fn(&Strip) -> f64| strips.iter().map(value).fold(f64::NEG_INFINITY, f64::max);
        Self {
            is_listing: false,
            cell: None,
            start: least(|strip| strip.start),
            end: greatest(|strip| strip.end),
            top: least(|strip| strip.top),
            bottom: greatest(|strip| strip.bottom),
            size: strips.iter().map(|strip| strip.size).sum::<f64>() / strips.len() as f64,
            strips,
        }
    }

    pub(super) fn first(&self) -> &Strip {
        &self.strips[0]
    }

    fn last(&self) -> &Strip {
        &self.strips[self.strips.len() - 1]
    }

    /// From the middle letters of the first line to those of the last. Between two lines there is always room.
    pub(super) fn core(&self) -> (f64, f64) {
        (self.first().center() - 0.3 * self.size, self.last().center() + 0.3 * self.size)
    }

    /// How far two groups are from being in the same row, by their first lines or by their middles, in font sizes.
    pub(super) fn offset(&self, other: &Self) -> f64 {
        let middle = |group: &Self| (group.first().center() + group.last().center()) / 2.0;
        let by_first = (self.first().center() - other.first().center()).abs();
        by_first.min((middle(self) - middle(other)).abs()) / self.size.max(other.size)
    }

    /// Whether the next group is one more line of the same address or listing.
    fn is_joined_by(&self, next: &Self) -> bool {
        let (last, line) = (self.last(), next.first());
        let is_single = next.strips.len() == 1 && (self.strips.len() == 1 || self.is_listing);
        let is_plain =
            ![self, next].iter().any(|group| group.cell.is_some() || marker::length(&group.first().text).is_some());
        let step = (line.center() - last.center()) / self.size;
        let is_below = (0.7..=TIGHT).contains(&step) && last.is_alike(line);
        let is_aligned = (line.start - last.start).abs() <= 0.6 * self.size;
        let is_code = letters::is_code(&last.text) || letters::is_code(&line.text);
        is_single && is_plain && is_below && (is_aligned || is_code)
    }

    fn append(&mut self, next: Self) {
        let mut strips = std::mem::take(&mut self.strips);
        strips.extend(next.strips);
        *self = Self { is_listing: true, ..Self::new(strips) };
    }

    /// `body` is the font size of most of the text.
    fn kind(&self, text: &str, body: f64) -> BlockKind {
        // Commands that ask for more end in three dots.
        let is_sentence = letters::ends_sentence(text) && !text.ends_with('…');
        let is_short = self.strips.len() <= 3 && text.chars().count() <= 120 && !text.ends_with(['.', '。']);
        if self.cell.is_some() {
            BlockKind::TableCell
        } else if marker::length(&self.first().text).is_some() {
            BlockKind::ListItem
        } else if self.size >= 1.25 * body && is_short {
            BlockKind::Heading
        } else if self.strips.len() == 1 && letters::measure(text) <= 12.0 && !is_sentence {
            BlockKind::Button
        } else {
            BlockKind::Paragraph
        }
    }

    /// `has_gaps` says whether the writer puts a space between Chinese or Japanese and Latin letters.
    pub(super) fn into_block(self, body: f64, has_gaps: bool) -> ArrangedBlock {
        let text = if self.is_listing { join::listing(&self.strips) } else { join::paragraph(&self.strips, has_gaps) };
        let lines = self.strips.iter().flat_map(|strip| &strip.parts).map(|&index| index as u32).collect();
        ArrangedBlock { kind: self.kind(&text, body), cell: self.cell, lines, text }
    }
}

/// Puts lines that follow each other closely into one group. The groups have to be in reading order.
pub(super) fn listed(groups: Vec<Group>) -> Vec<Group> {
    let mut result: Vec<Group> = Vec::with_capacity(groups.len());
    for group in groups {
        match result.last_mut() {
            Some(last) if last.is_joined_by(&group) => last.append(group),
            _ => result.push(group),
        }
    }
    result
}
