//! Finds the best way to write a translation into the place of the original: as large as that was, and only if there is
//! no other way with less air between the lines, smaller, narrower or cut off.

use crate::alignment::BlockAlignment;
use crate::breaker::Breaker;
use crate::columns;
use crate::fonts::{Font, Line, Strip};
use crate::frame::Frame;
use crate::hand::Hand;
use crate::languages::{cleaned, in_one_line};
use crate::room::BlockPlace;
use crate::style::BlockStyle;

/// The font may become smaller by this much, but no smaller than so many points.
const LEAST_SHARE: f64 = 0.8;
const LEAST_SIZE: f64 = 10.0;
/// From one size to the next one, in points.
pub(crate) const STEP: f64 = 0.5;
/// The fonts of Windows have no narrow letters. Made a little narrower than they are, they still look like themselves.
const NARROW: f64 = 0.9;
/// Narrow letters are not as large as others can be.
const LARGEST_NARROW: f64 = 0.92;
/// Lines hardly ever end where the room does.
const FILLED: f64 = 0.92;
/// Titles are short and heavy.
const TITLE_WEIGHT: f64 = 550.0;
const LONGEST_TITLE: usize = 80;
pub(crate) const DOTS: &str = "…";

/// A translation in its place, ready to be drawn.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Typeset {
    pub lines: Vec<Line>,
    /// Its size is the one in the end.
    pub font: Font,
    /// How wide the letters are compared with how the font has them.
    pub stretch: f64,
    /// Around everything that is drawn, in points. Letters may reach beyond their lines.
    pub ink: Option<Frame>,
    /// Not everything has found room.
    pub is_truncated: bool,
}

/// A text, and everything that decides what it looks like.
pub(crate) struct Setting<'a> {
    pub text: &'a str,
    /// That of the language in which the text is.
    pub hand: &'a Hand,
    pub style: &'a BlockStyle,
    pub place: &'a BlockPlace,
    /// Pixels per point.
    pub scale: f64,
}

/// Lines may be this wide, as long as they do not go further down. In points.
struct Width {
    width: f64,
    bottom: f64,
}

/// `largest` keeps the members of a family at the same size. None when the system cannot write the text at all.
pub(crate) fn set(
    text: &str,
    hand: &Hand,
    style: &BlockStyle,
    place: &BlockPlace,
    scale: f64,
    largest: f64,
) -> Option<Typeset> {
    let text = cleaned(text);
    // What cannot fit anyway only takes time.
    let most = 6 * capacity(hand, style, place) + 200;
    let end = text.char_indices().nth(most).map(|(end, _)| end);
    let text = match end {
        Some(end) => format!("{}{DOTS}", &text[..end]),
        None => text,
    };
    let setting = Setting { text: &text, hand, style, place, scale };
    if place.is_vertical { columns::typeset(&setting, largest) } else { setting.typeset(largest) }
}

/// About how many characters fit at full size, so that a model can keep to it.
pub(crate) fn capacity(hand: &Hand, style: &BlockStyle, place: &BlockPlace) -> usize {
    let latin = if style.is_monospaced { 0.61 } else { 0.51 };
    let letter = style.size * if hand.is_dense { 1.02 } else { latin };
    if place.is_vertical {
        let content = place.area.width() * place.area.height();
        return ((content / (letter * style.size * 1.4)) as usize).max(1);
    }
    let setting = Setting { text: "", hand, style, place, scale: 2.0 };
    let distance = style.size * setting.spacings()[0];
    let fitting = setting.widths().map(|Width { width, bottom }| {
        let lines = setting.line_count(style.size, distance, bottom);
        width * lines as f64 / letter * if lines > 1 { FILLED } else { 1.0 }
    });
    (fitting.into_iter().fold(0.0, f64::max) as usize).max(1)
}

pub(crate) fn least_size(size: f64) -> f64 {
    (LEAST_SHARE * size).max(LEAST_SIZE).min(size)
}

impl Setting<'_> {
    /// In lines from left to right, or from right to left.
    pub fn typeset(&self, largest: f64) -> Option<Typeset> {
        let least = least_size(self.style.size);
        let first = self.style.size.min(largest).max(least);
        if let Some(typeset) = self.fitting(first, least, 1.0) {
            return Some(typeset);
        }
        // Narrow letters are still better than words that end in the middle.
        if self.hand.is_dense || self.style.is_monospaced {
            return self.cut(least, 1.0);
        }
        let first = first.min(LARGEST_NARROW * self.style.size).max(least);
        self.fitting(first, least, NARROW).or_else(|| self.cut(least, NARROW))
    }

    /// The largest one that fits.
    fn fitting(&self, first: f64, least: f64, stretch: f64) -> Option<Typeset> {
        let mut size = first;
        loop {
            if let Some(typeset) = self.fit(size, stretch) {
                return Some(typeset);
            }
            if size <= least {
                return None;
            }
            size = (size - STEP).max(least);
        }
    }

    fn fit(&self, size: f64, stretch: f64) -> Option<Typeset> {
        let breaker = self.breaker(&self.style.font(size), stretch)?;
        // Titles and what stands in the middle look best when their lines are about as long as each other.
        let is_title = self.style.weight >= TITLE_WEIGHT && self.text.chars().count() <= LONGEST_TITLE;
        let is_even = is_title || self.style.alignment == BlockAlignment::Center;
        for spacing in self.spacings() {
            let distance = self.snapped(size * spacing);
            for Width { width, bottom } in self.widths() {
                let most = self.line_count(size, distance, bottom);
                if let Some(lines) = breaker.pleasant_lines(width, self.style.indent, most, is_even) {
                    let lines = lines.iter().map(|line| breaker.text(line).to_owned()).collect();
                    return Some(self.placed(lines, size, distance, stretch, false));
                }
            }
        }
        None
    }

    /// Leaves out what is too much, wherever there is the most room.
    fn cut(&self, size: f64, stretch: f64) -> Option<Typeset> {
        let font = self.style.font(size);
        let (breaker, spacings) = (self.breaker(&font, stretch)?, self.spacings());
        let distance = self.snapped(size * spacings[spacings.len() - 1]);
        let lines = |width: &Width| self.line_count(size, distance, width.bottom);
        let room = |width: &Width| width.width * lines(width) as f64;
        let [one, other] = self.widths();
        let widest = if room(&other) > room(&one) { other } else { one };
        let dots = self.hand.strip(DOTS, &font)?.width * stretch;
        let cuts = breaker.cut_lines(widest.width, self.style.indent, lines(&widest), dots);
        let is_truncated = cuts.iter().any(|cut| cut.has_dots);
        let lines = cuts.iter().map(|cut| dotted(breaker.text(&cut.line), cut.has_dots)).collect();
        Some(self.placed(lines, size, distance, stretch, is_truncated))
    }

    pub fn breaker(&self, font: &Font, stretch: f64) -> Option<Breaker<'_>> {
        let clusters = self.hand.clusters(self.text, font)?;
        Some(Breaker::new(self.text, clusters, font.size, stretch))
    }

    // Room

    /// A paragraph keeps the width it had and gets wider only when there are too many lines otherwise. A single line
    /// goes as far as it can before there is a second one.
    fn widths(&self) -> [Width; 2] {
        let (area, room) = (self.place.area, self.place.room);
        let own = (area.width() + 0.25 * self.style.size).min(room.width());
        let own = Width { width: own, bottom: self.place.depth };
        let all = Width { width: room.width(), bottom: room.bottom };
        if self.style.line_height.is_none() { [all, own] } else { [own, all] }
    }

    /// How far the lines are from each other compared with the size of the font, the best distance first.
    fn spacings(&self) -> Vec<f64> {
        let (usual, tightest) = if self.hand.is_dense { (1.42, 1.2) } else { (1.28, 1.12) };
        let Some(line_height) = self.style.line_height else { return vec![usual, tightest] };
        // The original shows how much air the page has. Dense writing needs more of it than Latin letters.
        let own = (line_height / self.style.size).max(tightest);
        let airy = if self.hand.is_dense && !self.style.is_dense { own.max((1.1 * own).min(1.6)) } else { own };
        let mut spacings = vec![airy, own, own.min(usual), tightest];
        spacings.dedup();
        spacings
    }

    /// At least one, even if there is not enough room for it.
    fn line_count(&self, size: f64, distance: f64, bottom: f64) -> usize {
        let BlockPlace { room, middle, .. } = *self.place;
        let height = if self.place.is_centered {
            2.0 * (middle - room.top).min(room.bottom - middle) - 1.05 * size
        } else {
            bottom - middle - 0.55 * size
        };
        (height / distance).floor().max(0.0) as usize + 1
    }

    /// Lines stand on whole pixels, as everywhere on the screen.
    pub fn snapped(&self, length: f64) -> f64 {
        (length * self.scale).round().max(1.0) / self.scale
    }

    // Place

    fn placed(&self, lines: Vec<String>, size: f64, distance: f64, stretch: f64, is_truncated: bool) -> Typeset {
        let (style, place, font) = (self.style, self.place, self.style.font(size));
        let height = lines.len().saturating_sub(1) as f64 * distance;
        let middle = if place.is_centered { place.middle - height / 2.0 } else { place.middle };
        let first = self.snapped(middle + self.hand.proportions(font.family).rise * size);
        let (mut placed, mut inks) = (Vec::with_capacity(lines.len()), Vec::with_capacity(lines.len()));
        for (index, text) in lines.into_iter().enumerate() {
            let base = first + index as f64 * distance;
            let Strip { width, ink } = self.hand.strip(&text, &font).unwrap_or_default();
            let (width, ink) =
                (width * stretch, ink.map(|ink| Frame { left: ink.left * stretch, right: ink.right * stretch, ..ink }));
            let (left, right) = ink.map_or((0.0, width), |ink| (ink.left, ink.right));
            // What begins at an edge begins where all texts begin there. Everywhere else it is the letters that people
            // see.
            let x = match style.alignment {
                BlockAlignment::Leading => place.area.left + if index == 0 { style.indent } else { 0.0 },
                BlockAlignment::Center => place.area.middle_x() - (left + right) / 2.0,
                BlockAlignment::Trailing => place.area.right - right,
            };
            let x = x.max(place.room.left).min((place.room.right - width).max(place.room.left));
            inks.extend(ink.map(|ink| ink.moved(x, base)));
            placed.push(Line { text, x, y: base });
        }
        Typeset { lines: placed, font, stretch, ink: Frame::around(inks), is_truncated }
    }
}

/// A line of the text, and dots in place of what is missing behind it.
pub(crate) fn dotted(line: &str, has_dots: bool) -> String {
    let line = in_one_line(line);
    if has_dots { line + DOTS } else { line }
}

#[cfg(test)]
mod tests;
