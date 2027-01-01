//! Paper that tests write on, in any fonts.

use std::sync::Arc;

use screenshot_image::{Image, Pixel, TextLook, text_look};
use screenshot_reading::Picture;

use super::fill;
use crate::fonts::{Font, Fonts, Line, Piece};
use crate::frame::{Frame, Part};
use crate::hand::Hand;
use crate::reference::over;

pub(crate) struct Paper {
    fonts: Arc<dyn Fonts>,
    size: Part,
    /// Pixels per point.
    pub scale: f64,
    pub pixels: Vec<Pixel>,
}

impl Paper {
    /// Measures are in pixels.
    pub fn new(fonts: &Arc<dyn Fonts>, (width, height): (i32, i32), scale: f64, color: u32) -> Self {
        let size = Part::new(0, 0, width, height);
        let mut paper = Self { fonts: fonts.clone(), size, scale, pixels: vec![[0; 4]; (width * height) as usize] };
        paper.fill(size, color);
        paper
    }

    pub fn fill(&mut self, part: Part, color: u32) {
        fill(&mut self.pixels, self.size.width(), part.into(), self.size, color);
    }

    /// Writes a line the way programs do. `x` and `y` are where it begins and the line that it stands on, in points.
    /// Returns the box around its letters, in points.
    pub fn write(&mut self, text: &str, language: &str, font: &Font, (x, y): (f64, f64), color: u32) -> Frame {
        let lines = [Line { text: text.into(), x, y }];
        self.draw(language, font, &lines, 1.0, color);
        let strip = Hand::new(self.fonts.clone(), language).strip(text, font).expect("a line can be measured");
        strip.ink.expect("there are letters in it").moved(x, y)
    }

    pub fn draw(&mut self, language: &str, font: &Font, lines: &[Line], stretch: f64, color: u32) {
        let piece =
            Piece { lines, font: *font, color, stretch, scale: self.scale, origin: (0.0, 0.0), clip: self.size };
        let size = (self.size.width() as u32, self.size.height() as u32);
        let letters = self.fonts.draw(size, language, &[piece]).expect("letters can be drawn");
        for (pixel, letter) in self.pixels.iter_mut().zip(letters) {
            *pixel = over(letter, *pixel);
        }
    }

    pub fn picture(&self) -> Picture {
        let (width, height) = (self.size.width() as u32, self.size.height() as u32);
        Picture::new(width, height, self.scale, self.pixels.as_flattened().to_vec()).expect("it has a size")
    }

    /// What the core sees in a box, which is in points.
    pub fn look(&self, area: Frame, is_dense: bool) -> Option<TextLook> {
        let (width, height) = (self.size.width() as usize, self.size.height() as usize);
        let image = Image::new(self.pixels.as_flattened(), width, height, width * 4).ok()?;
        text_look(&image, Part::around(area.scaled(self.scale), self.size).into(), self.scale, is_dense)
    }

    /// Whether there is anything dark in a row or in a column of pixels.
    pub fn is_dark(&self, place: i32, is_row: bool) -> bool {
        let (width, count) = (self.size.width(), if is_row { self.size.width() } else { self.size.height() });
        let at = |other: i32| if is_row { place * width + other } else { other * width + place };
        (0..count).any(|other| self.pixels[at(other) as usize][0] < 128)
    }

    /// From where to where there are rows or columns next to each other that have something dark in them.
    pub fn stretches(&self, is_row: bool) -> Vec<(i32, i32)> {
        let count = if is_row { self.size.height() } else { self.size.width() };
        let mut found: Vec<(i32, i32)> = Vec::new();
        for place in (0..count).filter(|&place| self.is_dark(place, is_row)) {
            match found.last_mut() {
                Some((_, end)) if *end == place => *end += 1,
                _ => found.push((place, place + 1)),
            }
        }
        found
    }
}
