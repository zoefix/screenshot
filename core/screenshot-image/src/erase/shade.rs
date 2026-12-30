//! Light and shadow around letters on a picture.
//!
//! A picture is brighter in one place and darker in another anyway, so being darker next to a letter proves nothing.
//! But whatever letters cast has their shape, only softer. If the picture follows that shape in most places along the
//! line, this is no coincidence.

use super::region::{Region, flooded};
use super::squares::{details, median, sums};
use super::{halo, membrane};

/// How soft the shape may be, and how far below the letters it may lie, in points.
const SHAPES: [(f64, f64); 3] = [(1.5, 1.0), (1.5, 0.0), (3.0, 1.0)];

/// How far from the letters to compare, and how far around a pixel to look for what is usual there, in points. What is
/// farther away may be the edge of the surface they stand on.
const CLOSE: f64 = 2.0;
const AROUND: f64 = 3.0;

/// The number of places along the line, and how well they have to agree: the mean of what they say compared with its
/// uncertainty.
const PLACES: usize = 10;
const CERTAIN: f64 = 3.5;

/// The smallest change of brightness that anyone sees, in levels.
const VISIBLE: f64 = 3.0;

/// Finds the pixels that the letters in the mask make brighter or darker, or none if they do not seem to.
pub(super) fn find(region: &Region, letters: &[bool]) -> Option<Vec<bool>> {
    let (width, scale) = (region.width, region.scale);
    let is_close = around(letters, width, ((CLOSE * scale).round() as usize).max(2));
    let radius = ((AROUND * scale).round() as usize).max(2);
    let brightness: Vec<f32> = region.pixels.iter().map(membrane::brightness).collect();
    let mut picture = details(&brightness, &is_close, width, radius);
    clip(&mut picture, &is_close);

    let mut best: Option<(Likeness, Vec<f32>)> = None;
    for (softness, drop) in SHAPES {
        let shape = softened(letters, width, ((softness * scale * 0.87).round() as usize).max(1));
        let shape = lowered(&shape, (drop * scale).round() as usize * width);
        let likeness = Likeness::new(region, &picture, &details(&shape, &is_close, width, radius));
        if best.as_ref().is_none_or(|(best, _)| likeness.strength > best.strength) {
            best = Some((likeness, shape));
        }
    }
    let (likeness, shape) = best.filter(|(likeness, _)| likeness.certainty.abs() > CERTAIN)?;
    let is_seen = |(shape, is_near): (&f32, bool)| is_near && (likeness.factor * f64::from(*shape)).abs() > VISIBLE;
    Some(shape.iter().zip(around(letters, width, halo::reach(scale))).map(is_seen).collect())
}

/// The pixels around the letters, at most so many steps away.
fn around(letters: &[bool], width: usize, reach: usize) -> Vec<bool> {
    let mut around = flooded(letters.to_vec(), width, reach, |_| true);
    around.iter_mut().zip(letters).for_each(|(is_near, is_letter)| *is_near &= !is_letter);
    around
}

/// Limits the influence of the edges in a picture, which are much stronger than any shadow.
fn clip(details: &mut [f32], mask: &[bool]) {
    let mut sizes: Vec<f32> =
        details.iter().zip(mask).filter(|(_, is_set)| **is_set).map(|(detail, _)| detail.abs()).collect();
    // Three standard deviations, if they were spread normally.
    let limit = 3.0 * 1.48 * median(&mut sizes);
    details.iter_mut().for_each(|detail| *detail = detail.clamp(-limit, limit));
}

/// How a picture follows a shape.
struct Likeness {
    /// How much of what there is in the picture the shape explains, compared with other shapes.
    strength: f64,
    /// The brightness of the picture where the shape is 1.
    factor: f64,
    certainty: f64,
}

impl Likeness {
    fn new(region: &Region, details: &[f32], shape: &[f32]) -> Self {
        // For each place along the line the sums of the products and of the squares.
        let mut places = [(0.0_f64, 0.0_f64); PLACES];
        for (index, (detail, shape)) in details.iter().zip(shape).enumerate() {
            let x = (index % region.width).saturating_sub(region.frame.left);
            let (products, squares) = &mut places[(x * PLACES / region.frame.width()).min(PLACES - 1)];
            *products += f64::from(detail * shape);
            *squares += f64::from(shape * shape);
        }
        let (products, squares) = places.iter().fold((0.0, 0.0), |sums, place| (sums.0 + place.0, sums.1 + place.1));
        let factor = products / f64::max(squares, 1e-9);

        let factors: Vec<f64> = places.iter().filter(|place| place.1 > 1e-6).map(|place| place.0 / place.1).collect();
        let count = factors.len().max(1) as f64;
        let mean = factors.iter().sum::<f64>() / count;
        let variance = factors.iter().map(|factor| (factor - mean).powi(2)).sum::<f64>() / count;
        // A few places may well agree by chance.
        let certainty = if factors.len() < 4 { 0.0 } else { mean / (variance / count).sqrt().max(1e-9) };
        Self { strength: factor * products, factor, certainty }
    }
}

/// The letters as something soft, from 0 to 1. Three means over squares come close to a Gaussian.
fn softened(letters: &[bool], width: usize, radius: usize) -> Vec<f32> {
    let part = 1.0 / ((2 * radius + 1) * (2 * radius + 1)) as f32;
    let mut soft: Vec<f32> = letters.iter().map(|is_letter| f32::from(u8::from(*is_letter))).collect();
    for _ in 0..3 {
        soft = sums(&soft, width, radius);
        soft.iter_mut().for_each(|value| *value *= part);
    }
    soft
}

/// The same with a number of empty pixels, whole rows of them, in front.
fn lowered(shape: &[f32], count: usize) -> Vec<f32> {
    let count = count.min(shape.len());
    let mut lowered = vec![0.0; count];
    lowered.extend_from_slice(&shape[..shape.len() - count]);
    lowered
}

#[cfg(test)]
mod tests {
    use super::super::region::Area;
    use super::*;
    use crate::pixel::Pixel;

    const WIDTH: usize = 160;
    const HEIGHT: usize = 60;

    /// Upright strokes, 3 pixels wide, on a picture with waves and noise, and the shadow they cast.
    fn picture(darkness: f32) -> (Region, Vec<bool>) {
        let is_letter = |x: usize, y: usize| (20..140).contains(&x) && (20..40).contains(&y) && x % 9 < 3;
        let letters: Vec<bool> = (0..WIDTH * HEIGHT).map(|index| is_letter(index % WIDTH, index / WIDTH)).collect();
        let shadow = lowered(&softened(&letters, WIDTH, 2), WIDTH);
        let mut random = 1_u32;
        let color = |(index, (is_letter, shadow)): (usize, (&bool, &f32))| -> Pixel {
            random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let noise = (random >> 24) as f32 / 16.0;
            let wave = 30.0 * ((index % WIDTH) as f32 / 17.0 + (index / WIDTH) as f32 / 7.0).sin();
            let level = (130.0 + wave + noise - darkness * shadow) as u8;
            if *is_letter { [255; 4] } else { [level, level, level, 255] }
        };
        let region = Region {
            pixels: letters.iter().zip(&shadow).enumerate().map(color).collect(),
            width: WIDTH,
            height: HEIGHT,
            area: Area { top: 0, left: 0, bottom: HEIGHT, right: WIDTH },
            frame: Area { top: 18, left: 18, bottom: 42, right: 142 },
            size: 24,
            scale: 1.0,
            taken: vec![false; WIDTH * HEIGHT],
            ends: [true; 4],
        };
        (region, letters)
    }

    #[test]
    fn a_shadow_has_the_shape_of_the_letters() {
        let (region, letters) = picture(60.0);
        let shade = find(&region, &letters).unwrap();
        assert!(shade[30 * WIDTH + 26], "right beside a stroke");
        assert!(!shade[5 * WIDTH + 5] && !shade[30 * WIDTH + 155], "far away");
        assert!(shade.iter().zip(&letters).all(|(is_dark, is_letter)| !(*is_dark && *is_letter)));
        let count = shade.iter().filter(|is_dark| **is_dark).count();
        assert!((400..2500).contains(&count), "{count}");
    }

    #[test]
    fn a_picture_alone_is_no_shadow() {
        let (region, letters) = picture(0.0);
        assert!(find(&region, &letters).is_none());
        assert!(find(&region, &vec![false; letters.len()]).is_none());
        assert!(find(&region, &vec![true; letters.len()]).is_none());
    }

    #[test]
    fn a_soft_shape_keeps_its_weight() {
        let mut letters = [false; 31 * 31];
        letters[15 * 31 + 15] = true;
        let soft = softened(&letters, 31, 2);
        assert!((soft.iter().sum::<f32>() - 1.0).abs() < 1e-4);
        assert!(soft[15 * 31 + 15] > soft[15 * 31 + 17] && soft[15 * 31 + 17] > soft[15 * 31 + 20]);
        assert_eq!(lowered(&soft, 62)[17 * 31 + 15], soft[15 * 31 + 15]);
        assert_eq!(lowered(&[1.0, 2.0], 9), [0.0, 0.0]);
    }
}
