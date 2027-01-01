//! Fonts that are made up. With them every test knows where each letter is, on every system.

mod letters;
mod made;
mod paper;

use std::sync::Arc;

use screenshot_image::Pixel;
use screenshot_reading::is_dense;

use crate::fonts::{Cluster, Family, Font, Fonts, Piece, Strip};
use crate::frame::{Frame, Part};
use crate::hand::Hand;
use crate::reference::over;
use letters::{Sign, sign};

pub(crate) use made::{Made, colors, shown};
pub(crate) use paper::Paper;

/// The middle of capital letters and of characters, upwards from the line that they stand on, at a size of 1.
const LATIN_MIDDLE: f64 = 0.35;
const DENSE_MIDDLE: f64 = 0.325;

#[derive(Debug)]
struct StandIn;

pub(crate) fn fonts() -> Arc<dyn Fonts> {
    Arc::new(StandIn)
}

pub(crate) fn hand(language: &str) -> Hand {
    Hand::new(fonts(), language)
}

/// A letter in its place, in points from where the line begins.
struct Placed {
    letter: char,
    /// Where the next one begins in the text.
    end: usize,
    at: f64,
    width: f64,
    /// Compared with how the letter is made.
    stretch: f64,
}

/// How wide letters are compared with ordinary ones.
fn stretch(letter: char, font: &Font) -> f64 {
    match font.family {
        _ if is_dense(letter) => 1.0,
        Family::Code => 0.586 / letters::width(letter).max(0.1),
        Family::Former if font.weight > 500.0 => 1.08,
        Family::Former => 1.02,
        Family::Interface if font.weight > 500.0 => 1.06,
        Family::Interface => 1.0,
    }
}

/// Whether nobody can part it from the letter before it.
fn goes_on(before: Option<char>, letter: char) -> bool {
    before == Some('\u{200D}') || matches!(letter, '\u{300}'..='\u{36F}' | '\u{200D}' | '\u{FE00}'..='\u{FE0F}')
}

fn set(text: &str, language: &str, font: &Font) -> Vec<Placed> {
    let seams = font.seams(text, language);
    let (mut placed, mut at, mut before) = (Vec::<Placed>::new(), 0.0, None);
    for (start, letter) in text.char_indices() {
        let end = start + letter.len_utf8();
        if let Some(last) = placed.last_mut().filter(|_| goes_on(before, letter)) {
            last.end = end;
        } else {
            let stretch = stretch(letter, font);
            let width = letters::width(letter) * stretch * font.size;
            placed.push(Placed { letter, end, at, width, stretch });
            at += width;
        }
        before = Some(letter);
        if seams.iter().any(|seam| seam.end == end)
            && let Some(last) = placed.last_mut()
        {
            last.width += font.air();
            at += font.air();
        }
    }
    placed
}

impl Placed {
    /// Moves a part of the letter to where it is, in points from where the line begins and from what it stands on.
    fn part(&self, part: Frame, font: &Font) -> Frame {
        let (size, across) = (font.size, self.stretch * font.size);
        let (left, right) = (part.left * across, part.right * across);
        if !font.is_vertical {
            return Frame { left, right, top: part.top * size, bottom: part.bottom * size }.moved(self.at, 0.0);
        }
        let turned = if is_dense(self.letter) {
            // Upright, in the middle of the column and of its own room.
            let middle = self.width / 2.0 + DENSE_MIDDLE * size;
            Frame {
                left: left - size / 2.0,
                right: right - size / 2.0,
                top: middle + part.top * size,
                bottom: middle + part.bottom * size,
            }
        } else {
            // On its side, with the top on the right.
            Frame {
                left: (-part.bottom - LATIN_MIDDLE) * size,
                right: (-part.top - LATIN_MIDDLE) * size,
                top: left,
                bottom: right,
            }
        };
        turned.moved(0.0, self.at)
    }

    fn ink(&self, font: &Font) -> Option<Frame> {
        let Sign { left, right, bottom, top, .. } = sign(self.letter)?;
        Some(self.part(Frame { left, right, top: -top, bottom: -bottom }, font))
    }
}

impl Fonts for StandIn {
    fn clusters(&self, text: &str, language: &str, font: &Font) -> Option<Vec<Cluster>> {
        let cluster = |placed: Placed| {
            let next = text[placed.end..].chars().next();
            let is_joint =
                next.is_some_and(|next| !next.is_whitespace() && (is_dense(placed.letter) || is_dense(next)));
            Cluster {
                end: placed.end,
                width: placed.width,
                is_space: placed.letter.is_whitespace(),
                ends_line: placed.letter == '\n',
                may_end: placed.letter.is_whitespace() || placed.letter == '-' || is_joint || next.is_none(),
            }
        };
        Some(set(text, language, font).into_iter().map(cluster).collect())
    }

    fn strip(&self, text: &str, language: &str, font: &Font) -> Option<Strip> {
        let placed = set(text, language, font);
        let width = placed.last().map_or(0.0, |last| last.at + last.width);
        Some(Strip { width, ink: Frame::around(placed.iter().filter_map(|placed| placed.ink(font))) })
    }

    fn heights(&self, text: &str, _language: &str, font: &Font) -> Vec<(f64, f64)> {
        text.chars().filter_map(sign).map(|sign| (sign.bottom * font.size, sign.top * font.size)).collect()
    }

    fn draw(&self, size: (u32, u32), language: &str, pieces: &[Piece<'_>]) -> Option<Vec<Pixel>> {
        let sheet = Part::new(0, 0, size.0 as i32, size.1 as i32);
        let mut pixels = vec![[0; 4]; size.0 as usize * size.1 as usize];
        for piece in pieces {
            let clip = piece.clip.shared_with(sheet);
            for line in piece.lines {
                for placed in set(&line.text, language, &piece.font) {
                    let Some(sign) = sign(placed.letter) else { continue };
                    for bar in sign.bars(piece.font.weight) {
                        let bar = placed.part(bar, &piece.font);
                        let bar = Frame { left: bar.left * piece.stretch, right: bar.right * piece.stretch, ..bar };
                        let bar = bar.moved(line.x, line.y).scaled(piece.scale).moved(piece.origin.0, piece.origin.1);
                        fill(&mut pixels, sheet.width(), bar, clip, piece.color);
                    }
                }
            }
        }
        Some(pixels)
    }
}

/// Pixels that are only partly covered get as much of the color.
pub(crate) fn fill(pixels: &mut [Pixel], width: i32, bar: Frame, clip: Part, color: u32) {
    let [_, red, green, blue] = color.to_be_bytes();
    let part = Part::around(bar, clip);
    for y in part.top..part.bottom {
        for x in part.left..part.right {
            let across = bar.right.min(f64::from(x + 1)) - bar.left.max(f64::from(x));
            let down = bar.bottom.min(f64::from(y + 1)) - bar.top.max(f64::from(y));
            let share = (across * down).clamp(0.0, 1.0);
            let ink = [blue, green, red, u8::MAX].map(|channel| (f64::from(channel) * share).round() as u8);
            let pixel = &mut pixels[(y * width + x) as usize];
            *pixel = over(ink, *pixel);
        }
    }
}
