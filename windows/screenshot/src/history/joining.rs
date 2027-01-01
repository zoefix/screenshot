//! One picture out of several: one below the other or side by side, in the middle of each other, and as sharp as the sharpest.

use screenshot_output::Shot;

/// Twenty screens of a laptop, or thirteen with 5K. More would need gigabytes of memory for a moment.
const MOST_PIXELS: u64 = 200_000_000;
/// No image that this app can write has a longer side.
const LONGEST_SIDE: u64 = 32_768;

/// Where the parts go. They are drawn one after the other, so that never more than one of them is in memory.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    pub width: u32,
    pub height: u32,
    /// Pixels per point.
    pub scale: f64,
    places: Vec<Place>,
}

/// In pixels of the result.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Place {
    left: usize,
    top: usize,
    width: usize,
    height: usize,
}

impl Plan {
    /// `parts` are the sizes in pixels, each with its scale. Nothing when the result would be too large.
    pub fn new(parts: &[((u32, u32), f64)], is_down: bool) -> Option<Self> {
        let scale = parts.iter().map(|(_, scale)| *scale).fold(0.0, f64::max);
        if scale <= 0.0 || parts.iter().any(|(_, scale)| *scale <= 0.0) {
            return None;
        }
        let side = |pixels: u32, own: f64| ((f64::from(pixels) * scale / own).round() as u64).max(1);
        let sizes: Vec<(u64, u64)> =
            parts.iter().map(|&((width, height), own)| (side(width, own), side(height, own))).collect();
        let (across, along) = if is_down { (0, 1) } else { (1, 0) };
        let length = |size: &(u64, u64), axis: usize| if axis == 0 { size.0 } else { size.1 };
        let widest = sizes.iter().map(|size| length(size, across)).max()?;
        let longest: u64 = sizes.iter().map(|size| length(size, along)).sum();
        if widest.max(longest) > LONGEST_SIDE || widest * longest > MOST_PIXELS {
            return None;
        }
        let mut offset = 0;
        let places = sizes.iter().map(|size| {
            let margin = ((widest - length(size, across)) / 2) as usize;
            let start = std::mem::replace(&mut offset, offset + length(size, along) as usize);
            let (left, top) = if is_down { (margin, start) } else { (start, margin) };
            Place { left, top, width: size.0 as usize, height: size.1 as usize }
        });
        let places = places.collect();
        let (width, height) = if is_down { (widest, longest) } else { (longest, widest) };
        Some(Self { width: width as u32, height: height as u32, scale, places })
    }

    /// Nothing can be seen on it yet.
    pub fn canvas(&self) -> Shot {
        let pixels = vec![0; self.width as usize * self.height as usize * 4];
        Shot { pixels, width: self.width, height: self.height, scale: self.scale, is_shaped: false }
    }

    /// Puts a part in its place. It may have other pixels than the plan knows of, and then it is stretched.
    pub fn draw(&self, index: usize, part: &Shot, canvas: &mut Shot) {
        let Some(&place) = self.places.get(index) else { return };
        let (width, height) = (part.width as usize, part.height as usize);
        if width == 0 || height == 0 || part.pixels.len() < width * height * 4 {
            return;
        }
        let source = part.pixels.as_chunks::<4>().0;
        let row = canvas.width as usize;
        let lines = canvas.pixels.as_chunks_mut::<4>().0.chunks_exact_mut(row).skip(place.top).take(place.height);
        for (y, line) in lines.enumerate() {
            let line = &mut line[place.left..place.left + place.width];
            if (place.width, place.height) == (width, height) {
                line.copy_from_slice(&source[y * width..(y + 1) * width]);
                continue;
            }
            let (above, below, down) = between(y, place.height, height);
            for (x, pixel) in line.iter_mut().enumerate() {
                let (left, right, across) = between(x, place.width, width);
                let at = |column: usize, row: usize| source[row * width + column];
                let upper = mixed(at(left, above), at(right, above), across);
                let lower = mixed(at(left, below), at(right, below), across);
                *pixel = mixed(upper, lower, down);
            }
        }
    }
}

/// The two neighbours that a pixel of the result lies between, and how much there is of the second one, from 0 to 256.
fn between(index: usize, count: usize, length: usize) -> (usize, usize, u32) {
    let place = (index as f64 + 0.5) * length as f64 / count as f64 - 0.5;
    let place = place.clamp(0.0, (length - 1) as f64);
    let first = place.floor() as usize;
    (first, (first + 1).min(length - 1), ((place - place.floor()) * 256.0).round() as u32)
}

fn mixed(first: [u8; 4], second: [u8; 4], share: u32) -> [u8; 4] {
    std::array::from_fn(|channel| {
        let (first, second) = (u32::from(first[channel]), u32::from(second[channel]));
        ((first * (256 - share) + second * share + 128) >> 8) as u8
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shot(width: u32, height: u32, scale: f64, shade: u8) -> Shot {
        let pixels = [shade, shade, shade, 255].repeat(width as usize * height as usize);
        Shot { pixels, width, height, scale, is_shaped: false }
    }

    fn joined(parts: &[Shot], is_down: bool) -> Shot {
        let sizes: Vec<_> = parts.iter().map(|part| ((part.width, part.height), part.scale)).collect();
        let plan = Plan::new(&sizes, is_down).unwrap();
        let mut canvas = plan.canvas();
        parts.iter().enumerate().for_each(|(index, part)| plan.draw(index, part, &mut canvas));
        canvas
    }

    /// The first channel, and a point where nothing is.
    fn picture(shot: &Shot) -> Vec<String> {
        let sign = |pixel: &[u8]| if pixel[3] == 0 { '.' } else { char::from(pixel[0]) };
        let row = |row: &[u8]| row.chunks_exact(4).map(sign).collect();
        shot.pixels.chunks_exact(shot.width as usize * 4).map(row).collect()
    }

    #[test]
    fn puts_them_below_each_other_or_side_by_side() {
        let parts = [shot(4, 1, 1.0, b'a'), shot(2, 2, 1.0, b'b')];
        assert_eq!(picture(&joined(&parts, true)), ["aaaa", ".bb.", ".bb."]);
        assert_eq!(picture(&joined(&parts, false)), ["aaaabb", "....bb"]);
    }

    #[test]
    fn is_as_sharp_as_the_sharpest() {
        let result = joined(&[shot(2, 1, 1.0, b'a'), shot(4, 2, 2.0, b'b')], true);
        assert_eq!((result.width, result.height, result.scale), (4, 4, 2.0));
        assert_eq!(picture(&result), ["aaaa", "aaaa", "bbbb", "bbbb"]);
    }

    #[test]
    fn what_is_enlarged_becomes_soft_and_not_ragged() {
        let pixels = vec![0, 0, 0, 255, 200, 200, 200, 255];
        let narrow = Shot { pixels, width: 2, height: 1, scale: 1.0, is_shaped: false };
        let result = joined(&[narrow, shot(4, 2, 2.0, 9)], true);
        let shades: Vec<u8> = result.pixels[..16].iter().step_by(4).copied().collect();
        assert_eq!(shades, [0, 50, 150, 200]);
    }

    #[test]
    fn there_is_a_limit() {
        let large = ((16_000, 9_000), 2.0);
        assert!(Plan::new(&[large], true).is_some());
        assert_eq!(Plan::new(&[large, large], true), None, "too many pixels");
        assert_eq!(Plan::new(&[((20_000, 10), 1.0), ((20_000, 10), 1.0)], false), None, "too long");
        assert_eq!(Plan::new(&[], true), None);
        assert_eq!(Plan::new(&[((10, 10), 0.0)], true), None);
    }

    #[test]
    fn a_part_that_is_not_what_it_says_does_no_harm() {
        let plan = Plan::new(&[((4, 2), 1.0)], true).unwrap();
        let mut canvas = plan.canvas();
        plan.draw(0, &Shot { pixels: vec![1; 5], width: 4, height: 2, scale: 1.0, is_shaped: false }, &mut canvas);
        plan.draw(7, &shot(1, 1, 1.0, b'x'), &mut canvas);
        assert_eq!(picture(&canvas), ["....", "...."]);
        plan.draw(0, &shot(2, 1, 1.0, b'c'), &mut canvas);
        assert_eq!(picture(&canvas), ["cccc", "cccc"]);
    }
}
