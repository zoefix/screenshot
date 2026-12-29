//! Makes a part of an image unreadable for good.
//!
//! Nothing is drawn but averages over so many letters that hardly a trace of a single one is left in them, not even for
//! somebody who knows the font, the place and the seed. What is left drowns in noise of about the same strength.

mod drawing;
mod field;
#[cfg(test)]
mod tests;

use std::ops::Range;

use crate::elements::Rect;
use crate::image::{ImageMut, InvalidArgument};
use crate::pixel::Pixel;
use drawing::{Enlarger, overwrite};
use field::{Field, boundary, part_at, parts};

/// Blue, green, red and alpha from 0 to 255, premultiplied.
type Color = [f32; 4];

/// The standard deviation of the Gaussian every color is averaged with, in points, at the least and at the greatest
/// strength. The least one covers three letters of 40 points.
const SPREAD: [f64; 2] = [32.0, 64.0];

/// The side of a block in points.
const BLOCK: [f64; 2] = [12.0, 32.0];

/// Cells of the averages along one standard deviation.
const CELLS: f64 = 3.0;

/// Noise in the averages: a share of the contrast that was there, and a little where there was none.
const NOISE: f32 = 1.5;
const LEAST_NOISE: f32 = 4.0;

/// Noise from block to block, which also gives them the look of averages over nothing but the block.
const BLOCK_NOISE: f32 = 0.7;
const GREATEST_BLOCK_NOISE: f32 = 28.0;

/// How far the average of a block may come from beside its middle, as a part of its side.
const DISPLACEMENT: f64 = 0.35;

/// Levels per channel that are left in the blocks.
const LEVELS: f32 = 32.0;

/// Pixels that are worth a thread.
const SHARE: usize = 1 << 18;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RedactionMode {
    Pixelate,
    Blur,
    Fill { red: u8, green: u8, blue: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Redaction {
    pub mode: RedactionMode,
    /// From 0 to 1. Even 0 leaves no text of normal size readable.
    pub strength: f64,
    /// Pixels per point.
    pub scale: f64,
    /// The same seed gives the same noise.
    pub seed: u64,
}

/// The part of an image to overwrite, at least one pixel.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Area {
    columns: Range<usize>,
    rows: Range<usize>,
}

/// Overwrites the area, as far as it lies in the image. Only pixels inside of it have an influence on the result.
pub fn redact(image: &mut ImageMut<'_>, area: Rect, redaction: &Redaction) -> Result<(), InvalidArgument> {
    let Redaction { mode, strength, scale, seed } = *redaction;
    if !(0.0..=1.0).contains(&strength) || !(0.01..=64.0).contains(&scale) || area.width < 1 || area.height < 1 {
        return Err(InvalidArgument);
    }
    let area = Area {
        columns: clipped(area.x, area.width, image.width()),
        rows: clipped(area.y, area.height, image.height()),
    };
    if area.columns.is_empty() || area.rows.is_empty() {
        return Ok(());
    }
    let pixels = |[least, greatest]: [f64; 2]| (least + (greatest - least) * strength) * scale;
    match mode {
        RedactionMode::Pixelate => pixelate(image, &area, pixels(BLOCK), pixels(SPREAD), seed),
        RedactionMode::Blur => blur(image, &area, pixels(SPREAD), seed),
        RedactionMode::Fill { red, green, blue } => {
            overwrite(image, &area, || move |_: usize, out: &mut [Pixel]| out.fill([blue, green, red, u8::MAX]));
        }
    }
    Ok(())
}

/// The part of a stretch that lies between 0 and `limit`.
fn clipped(start: i32, length: i32, limit: usize) -> Range<usize> {
    let (start, limit) = (i64::from(start), limit as i64);
    let end = start + i64::from(length);
    start.clamp(0, limit) as usize..end.clamp(0, limit) as usize
}

fn pixelate(image: &mut ImageMut<'_>, area: &Area, side: f64, spread: f64, seed: u64) {
    let (width, height) = (area.columns.len(), area.rows.len());
    let (averages, contrast) = averages(image, area, spread, seed);
    let noise = contrast.map(|contrast| (contrast * BLOCK_NOISE).min(GREATEST_BLOCK_NOISE));
    let (columns, rows) = (parts(width, side), parts(height, side));
    let blocks: Vec<Pixel> = (0..columns * rows)
        .map(|index| {
            let (column, row) = (index % columns, index / columns);
            let mut random = Random::new(!seed, column, row);
            let place = |part: usize, parts: usize, length: usize, displacement: f64| {
                (part as f64 + 0.5 + DISPLACEMENT * displacement) * length as f64 / parts as f64
            };
            let x = place(column, columns, width, random.draw());
            let y = place(row, rows, height, random.draw());
            let shade = random.draw() as f32;
            block(averages.color(x, y), noise.map(|noise| noise * shade))
        })
        .collect();
    let blocks = blocks.as_slice();
    overwrite(image, area, || {
        move |y: usize, out: &mut [Pixel]| {
            let row = &blocks[part_at(y, rows, height) * columns..][..columns];
            for (column, block) in row.iter().enumerate() {
                out[boundary(column, columns, width)..boundary(column + 1, columns, width)].fill(*block);
            }
        }
    });
}

/// The color of a block: noise on top of its average, reduced to a few levels.
fn block(average: Color, noise: Color) -> Pixel {
    let alpha = (average[3] + 0.5) as u8;
    std::array::from_fn(|channel| {
        if channel == 3 {
            return alpha;
        }
        let step = 255.0 / (LEVELS - 1.0);
        let level = ((average[channel] + noise[channel]) / step).round() * step;
        ((level + 0.5) as u8).min(alpha)
    })
}

fn blur(image: &mut ImageMut<'_>, area: &Area, spread: f64, seed: u64) {
    let (averages, _) = averages(image, area, spread, seed);
    let splines = Enlarger::splines(averages.columns, area.columns.len());
    let (averages, splines, height) = (&averages, splines.as_slice(), area.rows.len());
    overwrite(image, area, || {
        let mut enlarger = Enlarger::new(averages, splines, height);
        move |y: usize, out: &mut [Pixel]| enlarger.draw(y, out)
    });
}

/// The averages with noise in them, and the contrast there was before.
fn averages(image: &ImageMut<'_>, area: &Area, spread: f64, seed: u64) -> (Field, Color) {
    let mut cells = Field::average(image, area, spread / CELLS);
    let contrast = cells.contrast(&cells.blurred(spread));
    let columns = cells.columns;
    for (index, color) in cells.colors.iter_mut().enumerate() {
        let noise = Random::new(seed, index % columns, index / columns).draw() as f32;
        for (channel, contrast) in color[..3].iter_mut().zip(contrast) {
            *channel += (contrast * NOISE + LEAST_NOISE) * noise;
        }
    }
    let mut averages = cells.blurred(spread);
    for color in &mut averages.colors {
        let alpha = color[3];
        for channel in &mut color[..3] {
            *channel = channel.clamp(0.0, alpha);
        }
    }
    (averages, contrast)
}

/// Numbers from -1 to 1 for a place in a grid, without any pattern (SplitMix64).
struct Random(u64);

impl Random {
    fn new(seed: u64, column: usize, row: usize) -> Self {
        Self(seed ^ ((column as u64) << 32) ^ row as u64)
    }

    fn draw(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        mixed ^= mixed >> 31;
        (mixed >> 32) as f64 / f64::from(u32::MAX) * 2.0 - 1.0
    }
}
