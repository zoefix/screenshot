//! Compares a scene with its translation. Goes by nothing but the pixels and what is known about the scene.

use std::collections::BTreeMap;
use std::sync::Arc;

use screenshot_image::Pixel;
use screenshot_lettering::{Family, Fonts, Frame, Part};
use screenshot_reading::Area;
use screenshot_translation::{LetteredBlock, PageBlock, TranslationPage};

use crate::ruler::Ruler;
use crate::scene::{Fate, Known};
use crate::sheet::{Sheet, over};

/// How far a translation may be from its original, in points. In letters of more than 15 points it may be as much more
/// as they are larger.
pub const MOST_DISTANCE: f64 = 1.5;
const USUAL_SIZE: f64 = 15.0;

/// What was measured in one picture, or in several of them together.
#[derive(Debug, Clone, Copy, Default)]
pub struct Score {
    /// Lines that should be translated, and those of them that were found.
    pub lines: usize,
    pub found: usize,
    /// Texts that are still in their own language.
    pub left: usize,
    /// From the middle of the original to that of the translation: the largest one, in points.
    pub distance: f64,
    /// Translations that have left what they stand on, or have run into another one.
    pub outside: usize,
    /// Pixels in texts that have to stay as they are.
    pub changed: usize,
    /// Texts that did not find enough room.
    pub cut: usize,
    /// Seconds until the text is known, from there to the first translations, and until all of them are there.
    pub read: f64,
    pub first: f64,
    pub all: f64,
    /// The most memory that the process has asked for, in MB.
    pub memory: f64,
}

impl Score {
    /// How many of the lines were found, in percent.
    pub fn share(&self) -> f64 {
        if self.lines == 0 { 100.0 } else { 100.0 * self.found as f64 / self.lines as f64 }
    }

    /// The worst of both, or all together.
    pub fn add(&mut self, other: &Self) {
        self.lines += other.lines;
        self.found += other.found;
        self.left += other.left;
        self.distance = self.distance.max(other.distance);
        self.outside += other.outside;
        self.changed += other.changed;
        self.cut += other.cut;
        self.read = self.read.max(other.read);
        self.first = self.first.max(other.first);
        self.all = self.all.max(other.all);
        self.memory = self.memory.max(other.memory);
    }
}

/// Pictures of blocks that came together.
#[derive(Debug)]
pub struct Atlas {
    pub pixels: Vec<Pixel>,
    /// Of a row, in pixels.
    pub width: i32,
}

/// A finished translation, as the app gets it.
#[derive(Debug, Clone)]
pub struct Painted {
    pub atlas: Arc<Atlas>,
    pub block: LetteredBlock,
}

impl Painted {
    /// Where it belongs, and where it is in the atlas. None without a place, or when both are not just as large.
    fn places(&self, whole: Part) -> Option<(Part, Part)> {
        let sheet = Part::new(0, 0, self.atlas.width, self.atlas.pixels.len() as i32 / self.atlas.width.max(1));
        let (area, place) = (self.block.area.into(), self.block.place.into());
        let (area, place) = (Part::around(area, whole), Part::around(place, sheet));
        let is_alike = (area.width(), area.height()) == (place.width(), place.height());
        (is_alike && !area.is_empty()).then_some((area, place))
    }

    /// Each of its pixels, where that belongs in the picture.
    fn pixels(&self, whole: Part) -> impl Iterator<Item = (i32, i32, Pixel)> {
        let rows = self.places(whole).into_iter().flat_map(|(area, place)| {
            (0..area.height()).flat_map(move |y| (0..area.width()).map(move |x| (area, place, x, y)))
        });
        rows.map(move |(area, place, x, y)| {
            let index = (place.top + y) * self.atlas.width + place.left + x;
            (area.left + x, area.top + y, self.atlas.pixels[index as usize])
        })
    }
}

/// The picture with all of its translations, the way the app shows it.
pub fn shown(before: &Sheet, pieces: &BTreeMap<u32, Painted>) -> Vec<Pixel> {
    let (mut pixels, whole) = (before.pixels.clone(), before.whole());
    for piece in pieces.values() {
        for (x, y, letter) in piece.pixels(whole) {
            let pixel = &mut pixels[(y * whole.width() + x) as usize];
            *pixel = over(letter, *pixel);
        }
    }
    pixels
}

pub struct Judge<'a> {
    pub fonts: &'a dyn Fonts,
    pub known: &'a [Known],
    pub target: &'a str,
    pub page: &'a TranslationPage,
    /// By the identifier of the block.
    pub pieces: &'a BTreeMap<u32, Painted>,
    /// Before the translation, after it, and without any text.
    pub before: &'a Sheet,
    pub after: &'a [Pixel],
    pub blank: &'a Sheet,
}

impl Judge<'_> {
    /// The score without times, and which texts it is about.
    pub fn judge(&self) -> (Score, Vec<String>) {
        let (mut score, mut remarks) = (Score::default(), Vec::new());
        for text in self.known.iter().filter(|text| text.fate == Fate::Kept) {
            let changed: usize = text.lines.iter().map(|line| self.differences(line.grown(1.0, 1.0))).sum();
            score.changed += changed;
            if changed > 0 {
                remarks.push(format!("changed: {}", text.text));
            }
        }
        let mut written: BTreeMap<u32, Vec<Frame>> = BTreeMap::new();
        for text in self.known.iter().filter(|text| text.fate == Fate::Translated) {
            self.judge_text(text, &mut score, &mut remarks, &mut written);
        }

        let text = |id: &u32| self.pieces.get(id).map_or("", |piece| piece.block.text.as_str());
        for (id, lines) in &written {
            for (other, theirs) in written.range(id + 1..) {
                if lines.iter().any(|line| theirs.iter().any(|their| overlap(line, their))) {
                    score.outside += 1;
                    remarks.push(format!("overlapping: {} and {}", text(id), text(other)));
                }
            }
        }
        for piece in self.pieces.values().filter(|piece| piece.block.is_truncated) {
            score.cut += 1;
            remarks.push(format!("cut off: {}", piece.block.text));
        }
        // Nobody counts these, because there is nothing to compare them with. They are icons that somebody has read.
        let is_written = |block: &&PageBlock| self.pieces.contains_key(&block.id) && !self.has_text(block);
        let invented = self.page.blocks.iter().filter(is_written);
        remarks.extend(invented.map(|block| format!("there was no text: {}", block.text)));
        (score, remarks)
    }

    /// Whether a block was read where there really is a text.
    fn has_text(&self, block: &PageBlock) -> bool {
        let mut lines = self.known.iter().flat_map(|text| &text.lines);
        lines.any(|line| block.lines.iter().any(|area| covers(*area, line)))
    }

    fn judge_text(
        &self,
        text: &Known,
        score: &mut Score,
        remarks: &mut Vec<String>,
        written: &mut BTreeMap<u32, Vec<Frame>>,
    ) {
        let blocks = &self.page.blocks;
        let is_found = |line: &&Frame| blocks.iter().flat_map(|block| &block.lines).any(|area| covers(*area, line));
        let found = text.lines.iter().filter(is_found).count();
        score.lines += text.lines.len();
        score.found += found;
        if found < text.lines.len() {
            remarks.push(format!("not found: {}", text.text));
        }
        let block = self.block(text);
        let Some((block, piece)) = block.and_then(|block| Some((block, self.pieces.get(&block.id)?))) else {
            score.left += 1;
            remarks.push(format!("not translated: {}", text.text));
            return;
        };
        let (lines, translation) = (self.lines(piece, text), &piece.block.text);
        let (Some(around), Some(first)) = (Frame::around(lines.iter().copied()), block.lines.first()) else { return };
        written.insert(block.id, lines.clone());
        if !text.container.grown(1.0, 1.0).contains(around) {
            score.outside += 1;
            remarks.push(format!("outside: {translation}"));
        }
        // Where something else was read together with it, there is nothing to compare.
        if !covers(*first, &text.lines[0]) {
            return;
        }
        let (scale, size) = (self.before.scale(), text.size);
        let distance = self.distance(text, &lines, translation) / scale * (USUAL_SIZE * scale / size).min(1.0);
        score.distance = score.distance.max(distance);
        if distance > MOST_DISTANCE {
            remarks.push(format!("off by {distance:.1} points: {translation}"));
        }
    }

    fn block(&self, text: &Known) -> Option<&PageBlock> {
        self.page.blocks.iter().find(|block| is_about(block, text))
    }

    /// How far people see the translation from where the original was, in pixels. On a button that is also true from
    /// left to right.
    fn distance(&self, text: &Known, lines: &[Frame], translation: &str) -> f64 {
        let ruler = |text: &str| Ruler::new(self.fonts, text, self.target, Family::Interface);
        let (whole, first) = (ruler(translation), lines[0]);
        let about = first.height() / (whole.top + whole.bottom).max(0.1);
        let width = first.width() / about + 0.2;
        let beginning = Ruler::beginning(self.fonts, translation, self.target, width);
        let own = if lines.len() == 1 { whole } else { ruler(beginning) };
        // The letters of the line tell the size of the font, and that where the line runs.
        let size = first.height() / (own.top + own.bottom).max(0.1);
        let middle = first.top + (own.top - own.middle) * size;
        let mut distance = (middle - text.middle).abs();
        if let [_, .., last] = lines
            && text.lines.len() == 1
        {
            // Two lines may share the place of a single one, half above it and half below.
            let other = last.top + (whole.top - whole.middle) * size;
            distance = distance.min(((middle + other) / 2.0 - text.middle).abs());
        }
        let centers = Frame::around(lines.iter().copied()).zip(Frame::around(text.lines.iter().copied()));
        match centers {
            Some((one, other)) if text.is_centered => distance.max((one.middle_x() - other.middle_x()).abs()),
            _ => distance,
        }
    }

    /// How many pixels of a box are not what they were.
    fn differences(&self, area: Frame) -> usize {
        let (part, width) = (Part::around(area, self.before.whole()), self.before.whole().width());
        let places = (part.top..part.bottom).flat_map(|y| (part.left..part.right).map(move |x| y * width + x));
        places.filter(|&index| self.before.pixels[index as usize] != self.after[index as usize]).count()
    }

    /// The box around the letters of each line. What was put behind them does not count.
    fn lines(&self, piece: &Painted, text: &Known) -> Vec<Frame> {
        let whole = self.before.whole();
        let mut rows: BTreeMap<i32, (i32, i32)> = BTreeMap::new();
        for (x, y, letter) in piece.pixels(whole) {
            if is_letter(letter, text.color, self.blank.pixels[(y * whole.width() + x) as usize]) {
                let (left, right) = rows.entry(y).or_insert((x, x));
                (*left, *right) = ((*left).min(x), (*right).max(x));
            }
        }
        let mut lines: Vec<Frame> = Vec::new();
        for (y, (left, right)) in rows {
            let row = Frame::from(Part::new(left, y, right - left + 1, 1));
            match lines.last_mut() {
                // Between the strokes of 三 there is less room than between two lines.
                Some(last) if row.top - last.bottom < 0.12 * text.size => *last = last.joined(row),
                _ => lines.push(row),
            }
        }
        lines
    }
}

/// The text that a block was read from.
pub fn original<'a>(block: &PageBlock, known: &'a [Known]) -> Option<&'a Known> {
    known.iter().find(|text| is_about(block, text))
}

fn is_about(block: &PageBlock, text: &Known) -> bool {
    block.lines.iter().any(|area| covers(*area, &text.lines[0]))
}

fn covers(area: Area, line: &Frame) -> bool {
    let common = Frame::from(area).shared_with(*line).map_or(0.0, |common| common.width() * common.height());
    2.0 * common >= line.width() * line.height()
}

/// Soft edges may touch.
fn overlap(one: &Frame, other: &Frame) -> bool {
    one.shared_with(*other).is_some_and(|common| common.width() > 1.0 && common.height() > 1.0)
}

/// Whether it looks more like a letter than like what is behind it. Light around the letters does not.
fn is_letter(pixel: Pixel, color: u32, ground: Pixel) -> bool {
    let [blue, green, red, _] = color.to_le_bytes();
    let (seen, wanted) = (over(pixel, ground), [blue, green, red, u8::MAX]);
    let difference = |other: Pixel| -> u32 {
        seen.iter().zip(&other).take(3).map(|(one, other)| u32::from(one.abs_diff(*other))).sum()
    };
    pixel[3] > 0 && difference(wanted) < difference(ground)
}
