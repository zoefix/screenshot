//! Where the scenes are drawn, in points from the upper left corner. Remembers every text.

use screenshot_image::Pixel;
use screenshot_lettering::{Family, Font, Fonts, Frame, Line, Part, Piece};

use crate::icons::{self, Icon};
use crate::ruler::Ruler;
use crate::scene::{Fate, Known, Phrase, Way};
use crate::sheet::Sheet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    Leading,
    Center,
    Trailing,
}

/// How a text looks.
#[derive(Debug, Clone, Copy)]
pub struct Style {
    pub size: f64,
    pub weight: f64,
    pub color: u32,
    pub edge: Edge,
    /// Lines are broken where it ends.
    pub width: Option<f64>,
    pub line_height: Option<f64>,
    pub is_code: bool,
    pub has_shadow: bool,
}

/// An ordinary text. All others say what is different.
pub const PLAIN: Style = Style {
    size: 13.0,
    weight: 400.0,
    color: 0x1C1C1E,
    edge: Edge::Leading,
    width: None,
    line_height: None,
    is_code: false,
    has_shadow: false,
};
pub const STRONG: f64 = 600.0;
pub const BOLD: f64 = 700.0;

impl Style {
    fn font(&self) -> Font {
        let family = if self.is_code { Family::Code } else { Family::Interface };
        Font { weight: self.weight, ..Font::new(family, self.size) }
    }

    /// From one line to the next.
    fn step(&self) -> f64 {
        self.line_height.unwrap_or(1.4 * self.size)
    }
}

pub struct Canvas<'a> {
    fonts: &'a dyn Fonts,
    way: Way,
    sheet: Sheet,
    /// Without any text there is only the background, to tell the letters from it.
    has_text: bool,
    pub whole: Frame,
    known: Vec<Known>,
    /// What the texts mean, for somebody who has to translate them.
    phrases: Vec<Phrase>,
}

impl<'a> Canvas<'a> {
    pub fn new(fonts: &'a dyn Fonts, size: (f64, f64), scale: f64, way: Way, has_text: bool) -> Self {
        let whole = Frame::new(0.0, 0.0, size.0, size.1);
        let sheet = Sheet::new(size, scale);
        Self { fonts, way, sheet, has_text, whole, known: Vec::new(), phrases: Vec::new() }
    }

    pub fn into_parts(self) -> (Sheet, Vec<Known>, Vec<Phrase>) {
        (self.sheet, self.known, self.phrases)
    }

    // Shapes

    pub fn fill(&mut self, area: Frame, color: u32) {
        self.sheet.fill(area, color, 0.0, 1.0);
    }

    /// With round corners.
    pub fn plate(&mut self, area: Frame, color: u32, radius: f64) {
        self.sheet.fill(area, color, radius, 1.0);
    }

    pub fn stroke(&mut self, area: Frame, color: u32, radius: f64) {
        self.sheet.stroke(area, color, radius, 1.0);
    }

    pub fn gradient(&mut self, area: Frame, colors: &[u32]) {
        self.sheet.gradient(area, colors);
    }

    pub fn grain(&mut self, count: usize) {
        self.sheet.grain(count);
    }

    /// So that there is something else than text beside it.
    pub fn icon(&mut self, icon: Icon, area: Frame, color: u32) {
        icons::draw(&mut self.sheet, icon, area, color);
    }

    // Texts

    /// `place` is the line that the text stands on: where it begins, its middle or where it ends.
    pub fn write(&mut self, phrase: Phrase, place: (f64, f64), style: Style, container: Frame) {
        let language = self.way.source(self.phrases.len());
        let text = phrase.text(language);
        self.phrases.push(phrase);
        let fate = if text == phrase.text(self.way.target()) { Fate::Either } else { Fate::Translated };
        self.draw(&text, language, place, style, container, fate);
    }

    /// Something that is the same in every language. Returns where the next text on the same line may begin.
    pub fn keep(&mut self, text: &str, place: (f64, f64), style: Style) -> f64 {
        self.draw(text.trim_end(), "en", place, style, self.whole, Fate::Kept);
        let clusters = self.fonts.clusters(text, "en", &style.font()).unwrap_or_default();
        place.0 + clusters.iter().map(|cluster| cluster.width).sum::<f64>()
    }

    /// How much room the next text takes, for a bubble around it.
    pub fn size(&self, phrase: &Phrase, style: Style) -> (f64, f64) {
        let language = self.way.source(self.phrases.len());
        let lines = self.lines(&phrase.text(language), language, style);
        (lines.iter().map(|(_, length)| *length).fold(0.0, f64::max), lines.len() as f64 * style.step())
    }

    fn draw(&mut self, text: &str, language: &str, (x, y): (f64, f64), style: Style, container: Frame, fate: Fate) {
        let (font, scale) = (style.font(), self.sheet.scale());
        let (mut boxes, mut base) = (Vec::new(), y);
        for (line, length) in self.lines(text, language, style) {
            let left = match style.edge {
                Edge::Leading => x,
                Edge::Center => x - length / 2.0,
                Edge::Trailing => x - length,
            };
            let ink = self.fonts.strip(&line, language, &font).and_then(|strip| strip.ink).unwrap_or_default();
            let place = ink.moved(left, base).scaled(scale);
            if self.has_text {
                self.put(Line { text: line, x: left, y: base }, language, &font, style, place);
            }
            boxes.push(place);
            base += style.step();
        }
        let middle = y - Ruler::new(self.fonts, text, language, font.family).middle * style.size;
        self.known.push(Known {
            text: text.to_owned(),
            fate,
            lines: boxes,
            middle: middle * scale,
            size: style.size * scale,
            weight: style.weight,
            color: style.color,
            is_centered: style.edge == Edge::Center,
            container: container.scaled(scale),
        });
    }

    /// The lines of a text and how long they are.
    fn lines(&self, text: &str, language: &str, style: Style) -> Vec<(String, f64)> {
        let clusters = self.fonts.clusters(text, language, &style.font()).unwrap_or_default();
        let room = style.width.unwrap_or(f64::INFINITY);
        let (mut lines, mut first, mut start) = (Vec::new(), 0, 0);
        while first < clusters.len() {
            let (mut length, mut best, mut end) = (0.0, None, clusters.len());
            for (index, cluster) in clusters.iter().enumerate().skip(first) {
                length += cluster.width;
                if length > room && !cluster.is_space && index > first {
                    end = best.unwrap_or(index);
                    break;
                }
                best = if cluster.may_end { Some(index + 1) } else { best };
            }
            let line = text[start..clusters[end - 1].end].trim_end();
            let spaces = clusters[first..end].iter().rev().take_while(|cluster| cluster.is_space).count();
            let length = clusters[first..end - spaces].iter().map(|cluster| cluster.width).sum();
            lines.push((line.to_owned(), length));
            (first, start) = (end, clusters[end - 1].end);
        }
        lines
    }

    /// Draws a line. `ink` is the box around its letters, in pixels.
    fn put(&mut self, line: Line, language: &str, font: &Font, style: Style, ink: Frame) {
        // Edges are soft, and the shadow goes further than the letters.
        let margin = if style.has_shadow { 12.0 } else { 2.0 };
        let part = Part::around(ink.grown(margin, margin), self.sheet.whole());
        if part.is_empty() {
            return;
        }
        let lines = [line];
        let piece = Piece {
            lines: &lines,
            font: *font,
            color: style.color,
            stretch: 1.0,
            scale: self.sheet.scale(),
            origin: (f64::from(-part.left), f64::from(-part.top)),
            clip: Part::new(0, 0, part.width(), part.height()),
        };
        let size = (part.width() as u32, part.height() as u32);
        let Some(letters) = self.fonts.draw(size, language, &[piece]) else { return };
        if style.has_shadow {
            self.sheet.lay(&shadow(&letters, part.width() as usize), part);
        }
        self.sheet.lay(&letters, part);
    }
}

/// Black, soft, and two pixels further down.
fn shadow(letters: &[Pixel], width: usize) -> Vec<Pixel> {
    const REACH: usize = 2;
    let height = letters.len() / width;
    let mut shares: Vec<f32> = letters.iter().map(|pixel| f32::from(pixel[3]) / 255.0).collect();
    for round in 0..6 {
        let is_column = round % 2 == 1;
        let mean = |index: usize| {
            let (x, y) = (index % width, index / width);
            let (place, count, step) = if is_column { (y, height, width) } else { (x, width, 1) };
            let (from, to) = (place.saturating_sub(REACH), (place + REACH + 1).min(count));
            let first = index - (place - from) * step;
            (0..to - from).map(|other| shares[first + other * step]).sum::<f32>() / (2 * REACH + 1) as f32
        };
        shares = (0..shares.len()).map(mean).collect();
    }
    let down = 2 * width;
    let share = |index: usize| index.checked_sub(down).map_or(0.0, |above| shares[above]);
    (0..shares.len()).map(|index| [0, 0, 0, (share(index) * 0.6 * 255.0).round() as u8]).collect()
}
