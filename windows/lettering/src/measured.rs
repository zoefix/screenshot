//! What the letters of a block on the screen tell about it.

use screenshot_image::{Rect, TextLook};

use crate::colors;
use crate::families::middle;
use crate::frame::Frame;
use crate::hand::Hand;
use crate::languages::shows_height;
use crate::outline::Outline;
use crate::reference::Kind;
use crate::style::BlockStyle;

/// The space between two words, compared with the size.
const SPACE: f64 = 0.28;
/// What signs at the end of a line in Chinese, Japanese and Korean leave empty, on average.
const SIGN_ROOM: f64 = 0.15;
/// What a letter keeps for itself beside it.
const LETTER_ROOM: f64 = 0.05;
/// What is this much higher than the letters are, compared with the size, has something else in it.
const OTHER_INK: f64 = 0.2;
/// Nobody writes smaller or larger than this, in points.
const SIZES: (f64, f64) = (6.0, 400.0);
const USUAL_SIZE: f64 = 13.0;
/// So often letters are compared with those of the system.
const ROUNDS: usize = 3;

/// A block on the screen, and what was seen of it. Everything is in points.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct MeasuredBlock {
    pub style: BlockStyle,
    /// Around the letters of each line, as closely as it could be measured.
    pub lines: Vec<Frame>,
    /// From where the text begins to where its longest line ends, as high as lines of this size are.
    pub area: Frame,
    /// The middle of the first line: half way up the capital letters, or that of the characters in Chinese, Japanese
    /// and Korean. In a text that runs down it is the middle of the first column.
    pub middle: f64,
    /// The text runs down, in columns from right to left.
    pub is_vertical: bool,
}

/// A block as it was read.
#[derive(Clone, Copy)]
pub(crate) struct Original<'a> {
    pub text: &'a str,
    /// What the core has seen in the first of its lines. None where that is nothing.
    pub looks: &'a [Option<TextLook>],
    /// Those of all lines, in points. There is at least one.
    pub boxes: &'a [Frame],
    pub is_dense: bool,
    pub is_vertical: bool,
    /// Pixels per point.
    pub scale: f64,
}

impl MeasuredBlock {
    /// `hand` is the one that the original was written in. None when there is nothing to be seen.
    pub fn new(original: &Original<'_>, hand: &Hand) -> Option<Self> {
        let Original { text, looks, boxes, is_dense, is_vertical, scale } = *original;
        let seen: Vec<&TextLook> = looks.iter().flatten().collect();
        let content = |look: &&&TextLook| i64::from(look.ink.width) * i64::from(look.ink.height);
        // The longest line tells more than one with a single character in it.
        let largest = *seen.iter().max_by_key(content)?;
        let line = |(index, area): (usize, &Frame)| {
            let look = looks.get(index).and_then(Option::as_ref);
            look.map_or(*area, |look| outlined(look.ink, scale))
        };
        let lines: Vec<Frame> = boxes.iter().enumerate().map(line).collect();
        let first_box = *boxes.first()?;

        let color = colors::readable(colors::packed(largest.color), colors::packed(largest.background));
        let mut style = BlockStyle {
            is_monospaced: seen.iter().all(|look| look.is_monospaced),
            is_dense,
            color,
            ..BlockStyle::new(USUAL_SIZE)
        };
        // The core measures the height of the capital letters best. In a column it would take all of the letters for a
        // single one.
        let found = if is_vertical {
            middle(lines.iter().map(Frame::width))
        } else {
            middle(seen.iter().map(|look| look.height)) / scale
        };
        let proportions = *hand.proportions(style.family());
        let usual = if is_dense { proportions.characters } else { proportions.capitals };
        let latin = if shows_height(text) { Kind::High } else { Kind::Low };
        let kind = if is_dense { Kind::Dense } else { latin };
        // The core takes the small letters for capitals when there are no others.
        let low = if kind == Kind::Low { Outline::new(text, hand, &style) } else { None };
        let usual = low.map_or(usual, |outline| (-outline.ink.top / USUAL_SIZE).max(0.1));
        let family = style.family();
        let reference = |size: f64| if is_vertical { None } else { hand.reference(largest, family, kind, size, scale) };
        // How high letters of a size are that look as high as these.
        let height_at = |size: f64| reference(size).map_or(found, |reference| reference.height(found));
        let size = clamped(found / usual);
        if let Some(reference) = reference(size) {
            style.weight = reference.weight(largest.weight);
        }
        let first = clamped(height_at(size) / usual);
        style.size = first;

        let sizing = Sizing { original, lines: &lines, height_at: &height_at, usual, first };
        let (mut outline, mut drawn) = (Outline::new(text, hand, &style), first);
        // The system may have other letters at other sizes, so whatever was far off is compared once more.
        for _ in 0..ROUNDS {
            let Some(made) = &outline else { break };
            style.size = sizing.size(made, drawn);
            if (style.size / drawn - 1.0).abs() <= 0.05 {
                break;
            }
            (outline, drawn) = (Outline::new(text, hand, &style), style.size);
        }
        let growth = style.size / drawn;

        let steps = boxes.len() - 1;
        if steps > 0 {
            let last = boxes[steps];
            let way = if is_vertical {
                first_box.middle_x() - last.middle_x()
            } else {
                last.middle_y() - first_box.middle_y()
            };
            style.line_height = Some(way.abs() / steps as f64);
        }
        let whole = Frame::around(lines.iter().copied())?;
        if is_vertical {
            let middle = lines[0].middle_x();
            return Some(Self { style, lines, area: whole, middle, is_vertical });
        }

        let capitals = (proportions.capitals, proportions.ascenders);
        let outline = outline.map(|outline| outline.scaled(growth));
        let bases: Vec<Option<f64>> = looks.iter().map(|look| Some(look.as_ref()?.base? / scale)).collect();
        let middle = middle_of(&lines, &bases, first_box, outline.as_ref(), &style, capitals);
        let (area, indent) = placed(&lines, whole, middle, outline.as_ref(), &style, hand.is_leftward);
        style.indent = indent;
        Some(Self { style, lines, area, middle, is_vertical })
    }
}

/// The ink on the screen reaches about half a pixel further than the outlines on every side.
fn outlined(ink: Rect, scale: f64) -> Frame {
    let [x, y, width, height] = [ink.x, ink.y, ink.width, ink.height].map(f64::from);
    Frame::new(x + 0.5, y + 0.5, (width - 1.0).max(0.5), (height - 1.0).max(0.5)).scaled(1.0 / scale)
}

fn clamped(size: f64) -> f64 {
    size.clamp(SIZES.0, SIZES.1)
}

/// What the size of the font follows from.
struct Sizing<'a> {
    original: &'a Original<'a>,
    lines: &'a [Frame],
    /// The height of capital letters or of characters, in points, if they are of a size. What the core sees of a few pixels is a
    /// little different for each.
    height_at: &'a dyn Fn(f64) -> f64,
    /// That height, compared with the size.
    usual: f64,
    /// What the height says about the size at first sight.
    first: f64,
}

impl Sizing<'_> {
    /// The size with which the font of the system looks as large as the original. `drawn` is the one that `outline` was
    /// made with.
    fn size(&self, outline: &Outline, drawn: f64) -> f64 {
        let Original { boxes, is_dense, is_vertical, scale, .. } = *self.original;
        // Where the page has broken the text, spaces and the room around signs are not to be seen.
        let room = if is_dense { SIGN_ROOM } else { SPACE };
        let breaks = (self.lines.len() - 1) as f64 * room * drawn;
        let long = |line: &Frame| if is_vertical { line.height() } else { line.width() };
        let seen: f64 = self.lines.iter().map(long).sum();
        let by_length = |length: f64| drawn * seen / (length - breaks).max(1.0);

        let by_height = |height: f64| {
            if !is_dense || is_vertical {
                return height / self.usual;
            }
            let (bottom, top) = outline.characters;
            let size = drawn * height / (top - bottom).max(0.1 * drawn);
            // The strokes of a few characters, such as 二, are taken for several.
            let are_several = size < 0.6 * middle(boxes.iter().map(Frame::height)) / 1.15;
            if are_several { by_length(outline.ink.width()) } else { size }
        };

        // From its beginning to its end a line has many more pixels than from top to bottom. But that only tells the
        // size when the font is as wide as one that is known, and then letters of that size look as high as these.
        let fits = |size: &f64| {
            let height = (self.height_at)(clamped(*size));
            (size / by_height(height) - 1.0).abs() <= 0.03 + 0.5 / (height * scale)
        };
        let sizes: Vec<f64> = outline.lengths.iter().copied().map(by_length).filter(fits).collect();
        // When it may have been either of two fonts nobody can tell which, but between them nothing is far off.
        let by_lengths = sizes.iter().sum::<f64>() / sizes.len() as f64;
        let by_height = by_height((self.height_at)(self.first));
        let size = match sizes.len() {
            0 => by_height,
            // A sign at the end of a line in Chinese has an empty half that nobody can see, so there the height counts
            // as well.
            _ if is_dense && self.lines.len() > 1 => (by_lengths + by_height) / 2.0,
            _ => by_lengths,
        };
        // Designers use whole and half points.
        clamped((2.0 * size).round() / 2.0)
    }
}

/// The middle of the first line. `bases` is where the letters of each line stand, as far as the core has seen that, and
/// `proportions` are those of capital and of high small letters.
fn middle_of(
    lines: &[Frame],
    bases: &[Option<f64>],
    first_box: Frame,
    outline: Option<&Outline>,
    style: &BlockStyle,
    (capitals, ascenders): (f64, f64),
) -> f64 {
    let Some(outline) = outline else { return first_box.middle_y() };
    let (top, bottom) = (-outline.ink.top, -outline.ink.bottom);
    let (low, high) = outline.characters;
    let rise = if style.is_dense { (low + high) / 2.0 } else { capitals / 2.0 * style.size };
    let line_height = style.line_height.unwrap_or_default();
    let known: Vec<f64> = (bases.iter().enumerate())
        .filter_map(|(index, base)| base.map(|base| base - index as f64 * line_height))
        .collect();
    let base = if let [line] = lines {
        let bases = [line.top + top, line.bottom + bottom];
        // On a photo something above or below the letters may look as if it was one of them.
        if (bases[0] - bases[1]).abs() <= OTHER_INK * style.size {
            (bases[0] + bases[1]) / 2.0
        } else if let [base] = known[..] {
            base
        } else {
            let distance = |base: f64| (base - (top + bottom) / 2.0 - first_box.middle_y()).abs();
            if distance(bases[0]) <= distance(bases[1]) { bases[0] } else { bases[1] }
        }
    } else if !known.is_empty() {
        middle(known.into_iter())
    } else {
        // Nobody knows which letters are in which line, but nearly every one has a high letter.
        let usual = if style.is_dense { high } else { top.min(ascenders * style.size) };
        middle(lines.iter().enumerate().map(|(index, line)| line.top + usual - index as f64 * line_height))
    };
    let middle = base - rise;
    if (middle - first_box.middle_y()).abs() <= 0.4 * style.size { middle } else { first_box.middle_y() }
}

/// From where to where the text goes, and how much further in its first line begins.
fn placed(
    lines: &[Frame],
    whole: Frame,
    middle: f64,
    outline: Option<&Outline>,
    style: &BlockStyle,
    is_leftward: bool,
) -> (Frame, f64) {
    // Every letter keeps some room of its own on both sides. The texts in a column begin at the same place all the
    // same.
    let usual = LETTER_ROOM * style.size;
    let before = outline.map_or(0.0, |outline| outline.ink.left);
    let after = outline.map_or(0.0, |outline| outline.width - outline.ink.right);
    let begin = lines[0].left - before;
    let others = lines.iter().skip(1).map(|line| line.left - usual).reduce(f64::min).unwrap_or(begin);
    let left = if is_leftward { whole.left } else { begin.min(others) };
    let right = whole.right + if lines.len() == 1 { after.max(0.0) } else { usual };
    let indent = if !is_leftward && begin - left > 0.6 * style.size { begin - left } else { 0.0 };
    let height = (lines.len() - 1) as f64 * style.line_height.unwrap_or_default() + 1.2 * style.size;
    (Frame::new(left, middle - 0.6 * style.size, (right - left).max(1.0), height), indent)
}

#[cfg(test)]
mod tests;
