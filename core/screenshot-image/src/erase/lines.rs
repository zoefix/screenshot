//! Long thin lines: under headings and links, between the rows of a table, around cells and buttons.

use super::marks::Kind;
use super::region::{Area, Region};
use crate::pixel::{self, Pixel};

/// A long thin line in one color, along a row or a column.
#[derive(Debug, Clone, Copy)]
pub(super) struct Line {
    is_upright: bool,
    /// The row or the column.
    position: usize,
    start: usize,
    end: usize,
    color: Pixel,
}

impl Line {
    pub fn area(&self) -> Area {
        let Self { position, start, end, .. } = *self;
        if self.is_upright {
            Area { top: start, left: position, bottom: end, right: position + 1 }
        } else {
            Area { top: position, left: start, bottom: position + 1, right: end }
        }
    }

    fn pixels(&self, width: usize) -> impl Iterator<Item = usize> {
        let (origin, step) = if self.is_upright { (self.position, width) } else { (self.position * width, 1) };
        (self.start..self.end).map(move |place| origin + place * step)
    }

    /// Whether the line is part of the text, like the one under a link or through a price that is no longer valid.
    /// It is if it ends about where the letters end, and is no further below them than such lines are. A line that
    /// goes on beyond the letters belongs to the page and stays, however close it is, and so does one that is part of
    /// a border.
    pub fn belongs_to(&self, letters: &Area, region: &Region, kinds: &[Kind]) -> bool {
        let slack = region.size / 5 + 2;
        let (line, text) = (self.area(), letters.joined(&region.frame));
        let is_between = line.left + slack >= text.left && line.right <= text.right + slack;
        if self.is_upright {
            is_between && line.top + slack >= text.top && line.bottom <= text.bottom + slack
        } else {
            let is_close = line.top + 2 >= letters.top && line.top <= letters.bottom + region.size * 3 / 10 + 2;
            is_between
                && is_close
                && !(self.goes_on_at(self.start, region, kinds) && self.goes_on_at(self.end, region, kinds))
        }
    }

    /// Whether something that is no letter touches a line along a row at one of its ends.
    fn goes_on_at(&self, end: usize, region: &Region, kinds: &[Kind]) -> bool {
        let columns = end.saturating_sub(2)..(end + 2).min(region.width);
        let mut rows = self.position.saturating_sub(2)..(self.position + 3).min(region.height);
        rows.any(|y| kinds[y * region.width..][columns.clone()].contains(&Kind::Other))
    }

    /// Whether the area comes as close as a pixel to a line along a row, on its upper or its lower side.
    pub fn touches(&self, area: &Area) -> [bool; 2] {
        let is_there = !self.is_upright && self.start <= area.right && self.end >= area.left;
        let row = self.position;
        [
            is_there && row + 1 >= area.top && row <= area.top + 1,
            is_there && row + 2 >= area.bottom && row <= area.bottom,
        ]
    }

    /// Sets the kind of its pixels, as far as they have its color.
    pub fn draw(&self, region: &Region, alike: u8, kind: Kind, kinds: &mut [Kind]) {
        for index in self.pixels(region.width) {
            if pixel::difference(region.pixels[index], self.color) <= alike {
                kinds[index] = kind;
            }
        }
    }

    /// Goes on where letters were.
    pub fn close(&self, region: &Region, hole: &[bool], filling: &mut [Pixel]) {
        let mut color = self.color;
        for index in self.pixels(region.width) {
            if hole[index] {
                filling[index] = color;
            } else {
                color = region.pixels[index];
            }
        }
    }
}

/// Finds stretches of marks that are longer than any letter, thin, and mostly of one color.
pub(super) fn find(region: &Region, contrast: &[u8], is_upright: bool, alike: u8) -> Vec<Line> {
    let Region { width, height, size, ref pixels, .. } = *region;
    let (long, thin) = ((size + 6) * 5 / 4, (size / 8).max(3));
    let (count, length) = if is_upright { (width, height) } else { (height, width) };
    let (across, along) = if is_upright { (1, width) } else { (width, 1) };
    let mut lines = Vec::new();
    for position in 0..count {
        let mut place = 0;
        while place < length {
            let start = place;
            while place < length && contrast[position * across + place * along] > 0 {
                place += 1;
            }
            let stretch = start..place;
            place += 1;
            if stretch.len() < long {
                continue;
            }
            let color_at = |place: usize| pixels[position * across + place * along];
            let similar =
                |color: Pixel| stretch.clone().filter(move |&place| pixel::difference(color_at(place), color) <= alike);
            let samples = (0..7).map(|sample| color_at(start + (2 * sample + 1) * stretch.len() / 14));
            let Some(color) = samples.max_by_key(|color| similar(*color).count()) else { continue };
            // Paper on both sides, but not all of it, because letters may stand on the line.
            let paper = |position: usize| {
                stretch.clone().filter(|place| contrast[position * across + place * along] == 0).count()
            };
            let before = position.checked_sub(thin + 1).map_or(stretch.len(), paper);
            let after = if position + thin + 1 < count { paper(position + thin + 1) } else { stretch.len() };
            let is_thin = before.min(after) * 5 >= stretch.len() && before.max(after) * 2 >= stretch.len();
            if is_thin && similar(color).count() * 2 >= stretch.len() {
                let (first, last) = (similar(color).min(), similar(color).max());
                let (first, last) = (first.unwrap_or(start), last.unwrap_or(start));
                lines.push(Line { is_upright, position, start: first, end: last + 1, color });
            }
        }
    }
    lines
}
