//! The shadow of a rounded rectangle: black, blurred by a single Gaussian.
//!
//! A blurred rectangle is the product of two profiles. What the rounding cuts away from its corners is blurred once, as
//! a small tile, and taken off at all four of them. Blurring is linear, so this stays exact even where the corners of a
//! small image reach into each other.

use std::ops::Range;

use crate::pixel::{self, Pixel};

/// Standard deviations of the Gaussian that are kept. What lies beyond is far less than one level.
const SUPPORT: f64 = 3.5;

/// Pixels painted at a time.
const BLOCK: usize = 64;

/// A rounded rectangle on the canvas. `coverage` describes its top left corner, `corner` pixels square.
#[derive(Debug, Clone, Copy)]
pub(super) struct Shape<'a> {
    pub left: isize,
    pub top: isize,
    pub width: usize,
    pub height: usize,
    pub corner: usize,
    pub coverage: &'a [f32],
}

#[derive(Debug)]
pub(super) struct ShadowPainter {
    /// The blurred rectangle along the columns of the canvas, from 0 to 1.
    columns: Vec<f32>,
    /// The same along the rows, times the opacity in levels.
    rows: Vec<f32>,
    /// The blurred cut of the top left corner in levels, `side` pixels square.
    cut: Vec<f32>,
    side: usize,
    /// The canvas position where the top left tile begins and where the bottom right one ends.
    begin: (isize, isize),
    end: (isize, isize),
}

impl ShadowPainter {
    pub(super) fn new(shape: Shape<'_>, canvas: (usize, usize), sigma: f64, opacity: f64) -> Self {
        let weights = gaussian(sigma);
        let reach = (weights.len() / 2) as isize;
        let levels = opacity as f32 * 255.0;
        let scaled = |values: Vec<f32>| -> Vec<f32> { values.into_iter().map(|value| value * levels).collect() };
        Self {
            columns: profile(&weights, shape.left, shape.width, canvas.0),
            rows: scaled(profile(&weights, shape.top, shape.height, canvas.1)),
            cut: scaled(blurred_cut(&weights, shape.coverage, shape.corner)),
            side: if shape.corner == 0 { 0 } else { shape.corner + weights.len() - 1 },
            begin: (shape.left - reach, shape.top - reach),
            end: (shape.left + shape.width as isize + reach, shape.top + shape.height as isize + reach),
        }
    }

    /// Darkens `pixels`, which are the given columns of row `y`.
    pub(super) fn paint(&self, y: usize, columns: Range<usize>, pixels: &mut [Pixel]) {
        let strength = self.rows[y];
        if strength < 0.5 {
            return;
        }
        let y = y as isize;
        let cuts = [self.cut_row(y - self.begin.1), self.cut_row(self.end.1 - 1 - y)];
        for (start, pixels) in columns.step_by(BLOCK).zip(pixels.chunks_mut(BLOCK)) {
            let mut levels = [0.0; BLOCK];
            for (level, column) in levels.iter_mut().zip(&self.columns[start..]) {
                *level = strength * column;
            }
            for cut in cuts.into_iter().flatten() {
                self.take_off(cut, start as isize, &mut levels);
            }
            for (pixel, level) in pixels.iter_mut().zip(levels) {
                *pixel = pixel::over([0, 0, 0, (level + 0.5) as u8], *pixel);
            }
        }
    }

    fn cut_row(&self, index: isize) -> Option<&[f32]> {
        let index = usize::try_from(index).ok().filter(|&index| index < self.side)?;
        Some(&self.cut[index * self.side..][..self.side])
    }

    /// Takes a row of the cut off the levels from column `start` on: at the left corner as it is, at the right one
    /// mirrored.
    fn take_off(&self, cut: &[f32], start: isize, levels: &mut [f32]) {
        let (at, skipped, count) = overlap((start, levels.len()), (self.begin.0, self.side));
        for (level, cut) in levels[at..at + count].iter_mut().zip(&cut[skipped..]) {
            *level -= cut;
        }
        let (at, skipped, count) = overlap((start, levels.len()), (self.end.0 - self.side as isize, self.side));
        for (level, cut) in levels[at..at + count].iter_mut().zip(cut[..self.side - skipped].iter().rev()) {
            *level -= cut;
        }
    }
}

/// Where two stretches, given as start and length, have pixels in common: the offset into each and the length.
fn overlap(a: (isize, usize), b: (isize, usize)) -> (usize, usize, usize) {
    let start = a.0.max(b.0);
    let end = (a.0 + a.1 as isize).min(b.0 + b.1 as isize);
    if start < end { ((start - a.0) as usize, (start - b.0) as usize, (end - start) as usize) } else { (0, 0, 0) }
}

/// A sampled Gaussian, an odd number of weights that add up to 1.
fn gaussian(sigma: f64) -> Vec<f32> {
    let reach = (sigma * SUPPORT).ceil() as i32;
    if reach == 0 {
        return vec![1.0];
    }
    let values: Vec<f64> = (-reach..=reach).map(|x| (-0.5 * (f64::from(x) / sigma).powi(2)).exp()).collect();
    let sum: f64 = values.iter().sum();
    values.iter().map(|value| (value / sum) as f32).collect()
}

/// A line of `length` pixels from `start` on, after blurring, at each of the first `count` pixels.
fn profile(weights: &[f32], start: isize, length: usize, count: usize) -> Vec<f32> {
    let reach = (weights.len() / 2) as isize;
    let mut sum = 0.0;
    let sums: Vec<f64> = weights
        .iter()
        .map(|&weight| {
            sum += f64::from(weight);
            sum
        })
        .collect();
    // An edge from 0 to 1 after blurring, `distance` pixels behind the edge.
    let edge = |distance: isize| match usize::try_from(distance + reach) {
        Ok(index) => sums.get(index).copied().unwrap_or(1.0),
        Err(_) => 0.0,
    };
    (0..count as isize).map(|x| (edge(x - start) - edge(x - start - length as isize)) as f32).collect()
}

/// What the rounding takes away from the top left corner, blurred. The tile begins as far outside the shape as the
/// weights reach.
fn blurred_cut(weights: &[f32], coverage: &[f32], corner: usize) -> Vec<f32> {
    if corner == 0 {
        return Vec::new();
    }
    let side = corner + weights.len() - 1;
    let mut sideways = vec![0.0; corner * side];
    for (target, coverage) in sideways.chunks_exact_mut(side).zip(coverage.chunks_exact(corner)) {
        for (x, covered) in coverage.iter().enumerate() {
            add(&mut target[x..x + weights.len()], weights, 1.0 - covered);
        }
    }
    let mut tile = vec![0.0; side * side];
    for (y, row) in sideways.chunks_exact(side).enumerate() {
        for (target, &weight) in tile[y * side..].chunks_exact_mut(side).zip(weights) {
            add(target, row, weight);
        }
    }
    tile
}

fn add(target: &mut [f32], values: &[f32], factor: f32) {
    for (target, value) in target.iter_mut().zip(values) {
        *target += factor * value;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::corner;

    /// The same shadow the slow way: the whole shape, blurred in both directions at once.
    fn reference(shape: Shape<'_>, canvas: (usize, usize), sigma: f64, opacity: f64) -> Vec<f64> {
        let (width, height) = (shape.width as isize, shape.height as isize);
        let mask = |x: isize, y: isize| {
            if !(0..width).contains(&x) || !(0..height).contains(&y) {
                return 0.0;
            }
            let (x, y) = (x.min(width - 1 - x) as usize, y.min(height - 1 - y) as usize);
            if x < shape.corner && y < shape.corner { f64::from(shape.coverage[y * shape.corner + x]) } else { 1.0 }
        };
        let weights = gaussian(sigma);
        let reach = (weights.len() / 2) as isize;
        let mut levels = Vec::new();
        for y in 0..canvas.1 as isize {
            for x in 0..canvas.0 as isize {
                let mut sum = 0.0;
                for (dy, down) in (-reach..=reach).zip(&weights) {
                    for (dx, across) in (-reach..=reach).zip(&weights) {
                        sum += f64::from(down * across) * mask(x + dx - shape.left, y + dy - shape.top);
                    }
                }
                levels.push(sum * opacity * 255.0);
            }
        }
        levels
    }

    fn compare(size: (usize, usize), radius: f64, sigma: f64) {
        let corner = (radius * corner::EXTENT).ceil() as usize;
        let coverage = corner::coverage(radius, corner);
        let shape = Shape { left: 21, top: 17, width: size.0, height: size.1, corner, coverage: &coverage };
        let canvas = (size.0 + 40, size.1 + 45);
        let painter = ShadowPainter::new(shape, canvas, sigma, 0.715);
        let expected = reference(shape, canvas, sigma, 0.715);
        for (y, expected) in expected.chunks_exact(canvas.0).enumerate() {
            let mut row = vec![[0; 4]; canvas.0];
            painter.paint(y, 0..canvas.0, &mut row);
            for (x, (pixel, expected)) in row.iter().zip(expected).enumerate() {
                assert_eq!(pixel[..3], [0, 0, 0]);
                assert!((f64::from(pixel[3]) - expected).abs() < 0.51, "{} for {expected} at {x}, {y}", pixel[3]);
            }
        }
    }

    #[test]
    fn matches_a_blurred_mask() {
        compare((40, 30), 6.0, 4.0);
        compare((25, 90), 0.0, 5.0);
    }

    #[test]
    fn stays_exact_when_corners_reach_into_each_other() {
        compare((14, 12), 3.9, 6.0);
    }

    #[test]
    fn paints_any_part_of_a_row_alike() {
        let coverage = corner::coverage(8.0, 13);
        let shape = Shape { left: 40, top: 20, width: 120, height: 60, corner: 13, coverage: &coverage };
        let painter = ShadowPainter::new(shape, (200, 100), 7.0, 0.5);
        for y in [5, 22, 50, 79, 95] {
            let mut whole = vec![[200, 100, 50, 255]; 200];
            painter.paint(y, 0..200, &mut whole);
            let mut part = vec![[200, 100, 50, 255]; 90];
            painter.paint(y, 57..147, &mut part);
            assert_eq!(part, whole[57..147]);
        }
    }

    #[test]
    fn a_shadow_without_blur_is_the_shape() {
        let shape = Shape { left: 2, top: 1, width: 3, height: 2, corner: 0, coverage: &[] };
        let painter = ShadowPainter::new(shape, (6, 4), 0.0, 1.0);
        let alphas: Vec<u8> = (0..4)
            .flat_map(|y| {
                let mut row = [[0; 4]; 6];
                painter.paint(y, 0..6, &mut row);
                row.map(|pixel| pixel[3])
            })
            .collect();
        let (o, x) = (0, 255);
        assert_eq!(alphas, [o, o, o, o, o, o, o, o, x, x, x, o, o, o, x, x, x, o, o, o, o, o, o, o]);
    }
}
