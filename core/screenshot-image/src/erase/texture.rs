//! Text on a photo or a pattern. Letters are recognized by their color, because nobody knows what was behind them.

use super::ink::{self, Ink};
use super::marks::{Marks, Tolerance};
use super::membrane::{self, Color, rounded};
use super::region::{Area, Region, covered, flooded, paper_ring};
use super::{Erased, Reading, shade};
use crate::pixel::Pixel;

/// How much of a pixel has to be ink to make it part of a stroke, and part of its edge.
const STROKE: f32 = 0.45;
const EDGE: f32 = 0.12;

/// The least side of a square that is too large for a stroke. The strokes of small and heavy characters run together.
const SURFACE: usize = 12;

/// The largest difference between the pixels of a line that separates.
const ALIKE: u8 = 24;

/// The letters, and what has to go with them. There is no filling yet.
pub(super) fn read(region: &Region) -> Option<Box<Reading>> {
    let (width, height) = (region.width, region.height);
    let inks = ink::find(region)?;
    let mut is_ink = vec![false; region.pixels.len()];
    for ink in &inks {
        let limit = (0.4 * contrast_around(region, ink)).max(24.0);
        let is_close = region.pixels.iter().map(|pixel| ink::difference(*pixel, ink) <= limit).collect();
        let is_stroke = without_surfaces(is_close, width, height, (region.size * 3 / 4).max(SURFACE));
        is_ink.iter_mut().zip(is_stroke).for_each(|(is_ink, is_stroke)| *is_ink |= is_stroke);
    }
    // The pixels around ink are mixtures.
    let mixed = flooded(is_ink, width, 2, |_| true);
    if !mixed.contains(&false) {
        return None;
    }
    let (paper, contrast) = compare(region, &mixed, &inks);
    let mut marks = Marks::read(region, &paper, &contrast, &Tolerance { line: ALIKE, neighbors_touch: true });
    marks.claim(region);
    if !marks.has_letters() {
        return None;
    }

    let mut hole = flooded(marks.letters(), width, 1, |_| true);
    if let Some(shade) = shade::find(region, &hole) {
        hole.iter_mut().zip(shade).for_each(|(is_hole, is_shade)| *is_hole |= is_shade);
    }
    Some(Box::new(Reading { kind: Erased::Texture, paper, marks, hole, filling: Vec::new() }))
}

/// Guesses the paper behind everything that is close to ink. Returns it together with how much the strokes and their
/// edges stand out from it.
fn compare(region: &Region, mixed: &[bool], inks: &[Ink]) -> (Vec<Pixel>, Vec<u8>) {
    let mut paper: Vec<Color> = region.pixels.iter().map(|pixel| membrane::color(*pixel)).collect();
    membrane::close(&mut paper, mixed, region.width);
    let share = |(index, paper): (usize, &Color)| {
        inks.iter().map(|ink| coverage(&region.color(index), paper, ink)).fold(0.0, f32::max)
    };
    let shares: Vec<f32> = paper.iter().enumerate().map(share).collect();
    let strokes = shares.iter().zip(mixed).map(|(share, is_mixed)| *is_mixed && *share >= STROKE).collect();
    let drawn = flooded(strokes, region.width, 2, |index| shares[index] >= EDGE);
    let contrast = drawn.iter().zip(&paper).enumerate().map(|(index, (is_drawn, paper))| {
        if *is_drawn { (membrane::distance(&region.color(index), paper) as u8).max(1) } else { 0 }
    });
    (paper.iter().map(rounded).collect(), contrast.collect())
}

/// How much what is right around the box usually differs from the ink, but not less than letters have to.
fn contrast_around(region: &Region, ink: &Ink) -> f32 {
    let mut counts = [0; 256];
    for pixel in region.ring(paper_ring(region.size)) {
        counts[ink::difference(*pixel, ink) as usize] += 1;
    }
    (ink::median(&counts) as f32).max(40.0)
}

/// How much of a pixel is ink, going by where its color lies between the paper and the ink.
fn coverage(color: &Color, paper: &Color, ink: &Ink) -> f32 {
    let (mut product, mut square) = (0.0_f32, 0.0_f32);
    for ((color, paper), ink) in color.iter().zip(paper).zip(ink) {
        product += (color - paper) * (ink - paper);
        square += (ink - paper) * (ink - paper);
    }
    product / square.max(900.0)
}

/// Leaves out whatever a square of this side fits into. That is no stroke but something else in the color of the ink.
fn without_surfaces(mut mask: Vec<bool>, width: usize, height: usize, side: usize) -> Vec<bool> {
    // For each pixel the side of the largest square that ends there.
    let mut sides = vec![0_u32; mask.len()];
    for index in (0..mask.len()).filter(|&index| mask[index]) {
        let is_first = index < width || index.is_multiple_of(width);
        let smallest =
            if is_first { 0 } else { sides[index - 1].min(sides[index - width]).min(sides[index - width - 1]) };
        sides[index] = smallest + 1;
    }
    let squares = (0..mask.len()).filter(|&index| sides[index] as usize >= side).map(|index| {
        let (right, bottom) = (index % width + 1, index / width + 1);
        Area { top: bottom - side, left: right - side, bottom, right }
    });
    let surfaces = covered(squares, width, height);
    for (is_set, is_surface) in mask.iter_mut().zip(surfaces) {
        *is_set &= !is_surface;
    }
    mask
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strokes_stay_and_surfaces_go() {
        let (width, height) = (40, 30);
        let is_surface = |x: usize, y: usize| (20..36).contains(&x) && (5..25).contains(&y);
        // Two strokes, one of which runs into the surface.
        let is_stroke = |x: usize, y: usize| (3..6).contains(&x) || ((14..17).contains(&y) && x < 20);
        let mask: Vec<bool> = (0..width * height)
            .map(|index| (index % width, index / width))
            .map(|(x, y)| is_surface(x, y) || is_stroke(x, y))
            .collect();
        for (index, is_set) in without_surfaces(mask, width, height, 9).into_iter().enumerate() {
            let (x, y) = (index % width, index / width);
            assert_eq!(is_set, is_stroke(x, y), "{x}, {y}");
        }
    }

    #[test]
    fn coverage_is_the_share_of_ink() {
        let (paper, ink) = ([100.0, 100.0, 100.0, 255.0], [200.0, 0.0, 100.0]);
        assert_eq!(coverage(&[100.0, 100.0, 100.0, 255.0], &paper, &ink), 0.0);
        assert!((coverage(&[150.0, 50.0, 100.0, 255.0], &paper, &ink) - 0.5).abs() < 1e-6);
        assert!((coverage(&[200.0, 0.0, 100.0, 255.0], &paper, &ink) - 1.0).abs() < 1e-6);
    }
}
