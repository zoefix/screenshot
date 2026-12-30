//! Soft light and shadows around letters on even paper, which would give away where they were.

use super::membrane::{self, Color};
use super::region::around;
use super::squares::median;
use crate::pixel::Pixel;

/// How far to look for them, in points.
const REACH: f64 = 6.0;

/// The least pixels at some distance that tell anything about it.
const LEAST: usize = 8;

/// How far to look in pixels.
pub(super) fn reach(scale: f64) -> usize {
    (REACH * scale).ceil() as usize
}

/// The surroundings of some letters.
pub(super) struct Halo {
    /// Steps to the closest letter, or more than `reach`.
    distances: Vec<u8>,
    /// Whether that letter is higher up. Most shadows fall downwards.
    is_below: Vec<bool>,
    reach: usize,
}

impl Halo {
    /// Looks at everything up to `reach` steps away from the pixels in the mask.
    pub fn new(mask: &[bool], width: usize, reach: usize) -> Self {
        let far = (reach + 1) as u8;
        let mut distances: Vec<u8> = mask.iter().map(|is_letter| if *is_letter { 0 } else { far }).collect();
        let mut is_below = vec![false; mask.len()];
        // Each pixel with the row of the letter it comes from.
        let mut front: Vec<(usize, usize)> =
            (0..mask.len()).filter(|&index| mask[index]).map(|index| (index, index / width)).collect();
        for step in 1..=reach {
            let mut next = Vec::new();
            // Diagonal steps every other time come close to a circle. They come last, so that what lies beside a letter
            // does not count as below the row above.
            for is_diagonal in [false, true].into_iter().take(1 + step % 2) {
                for (index, row) in &front {
                    for neighbor in around(*index, width, mask.len()) {
                        let has_moved = [neighbor % width != index % width, neighbor / width != index / width];
                        if distances[neighbor] == far && (has_moved == [true; 2]) == is_diagonal {
                            distances[neighbor] = step as u8;
                            is_below[neighbor] = neighbor / width > *row;
                            next.push((neighbor, *row));
                        }
                    }
                }
            }
            front = next;
        }
        Self { distances, is_below, reach }
    }

    /// Whether a pixel is too far away for anything the letters could cast on it.
    pub fn is_outside(&self, index: usize) -> bool {
        usize::from(self.distances[index]) > self.reach
    }

    /// Whether a pixel is a letter, or as close to one as `extent` says.
    pub fn covers(&self, index: usize, extent: [usize; 2]) -> bool {
        usize::from(self.distances[index]) <= extent[usize::from(self.is_below[index])]
    }

    /// How many steps light or shadow reaches around the letters, and how many below them. `paper` is what there would
    /// be without it. Changes smaller than those the paper has on its own, the `noise`, are not to be seen.
    pub fn extent(&self, pixels: &[Pixel], paper: &[Color], noise: f32) -> [usize; 2] {
        let mut rings: Vec<[Vec<f32>; 3]> = vec![Default::default(); 2 * self.reach];
        for (index, steps) in self.distances.iter().enumerate() {
            let steps = usize::from(*steps);
            if steps == 0 || steps > self.reach {
                continue;
            }
            let color = membrane::color(pixels[index]);
            let ring = &mut rings[usize::from(self.is_below[index]) * self.reach + steps - 1];
            for (channel, values) in ring.iter_mut().enumerate() {
                values.push(color[channel] - paper[index][channel]);
            }
        }
        let least = (0.3 * noise).clamp(1.0, 4.0);
        let (beside, below) = rings.split_at_mut(self.reach);
        [beside, below].map(|rings| {
            let shifts: Vec<[f32; 3]> = rings
                .iter_mut()
                .map(|ring| if ring[0].len() < LEAST { [0.0; 3] } else { ring.each_mut().map(|values| median(values)) })
                .collect();
            fading(&shifts, least)
        })
    }
}

/// How many steps a change of color goes on in the same direction before it is less than `least`. 0 if it does not
/// fade: then it is part of the page.
fn fading(shifts: &[[f32; 3]], least: f32) -> usize {
    let size = |shift: &[f32; 3]| shift.iter().fold(0.0_f32, |most, value| most.max(value.abs()));
    let Some(first) = shifts.first() else { return 0 };
    if size(first) < 2.0 * least || size(first) * 3.0 < size(&shifts[shifts.len() / 3]) * 4.0 {
        return 0;
    }
    let goes_on = |shift: &&[f32; 3]| {
        let product: f32 = shift.iter().zip(first).map(|(a, b)| a * b).sum();
        product > 0.0 && size(shift) >= least
    };
    shifts[..shifts.len() * 5 / 6].iter().take_while(goes_on).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: usize = 60;
    const HEIGHT: usize = 50;

    /// A bar in the middle, 20 pixels wide and 6 high.
    fn letter() -> Vec<bool> {
        (0..WIDTH * HEIGHT)
            .map(|index| (20..40).contains(&(index % WIDTH)) && (20..26).contains(&(index / WIDTH)))
            .collect()
    }

    const PAPER: Pixel = [100, 120, 140, 255];

    /// What the surroundings of the bar look like if each pixel of the paper is changed.
    fn extent(halo: &Halo, change: impl Fn(usize, Pixel) -> Pixel) -> [usize; 2] {
        let pixels: Vec<Pixel> = (0..WIDTH * HEIGHT).map(|index| change(index, PAPER)).collect();
        halo.extent(&pixels, &vec![membrane::color(PAPER); pixels.len()], 0.2)
    }

    #[test]
    fn counts_the_steps_to_the_letters() {
        let halo = Halo::new(&letter(), WIDTH, 6);
        let distance = |x: usize, y: usize| halo.distances[y * WIDTH + x];
        assert_eq!([distance(30, 22), distance(30, 19), distance(30, 28), distance(42, 23)], [0, 1, 3, 3]);
        assert_eq!([distance(30, 14), distance(30, 13), distance(0, 0)], [6, 7, 7]);
        assert!(halo.is_below[28 * WIDTH + 30] && !halo.is_below[17 * WIDTH + 30] && !halo.is_below[22 * WIDTH + 43]);
        assert!(halo.is_outside(0) && !halo.is_outside(14 * WIDTH + 30));
        assert!(halo.covers(28 * WIDTH + 30, [0, 3]) && !halo.covers(17 * WIDTH + 30, [0, 3]));
    }

    #[test]
    fn finds_a_shadow_that_falls_down() {
        let halo = Halo::new(&letter(), WIDTH, 12);
        let shadow = |index: usize, [blue, green, red, alpha]: Pixel| {
            let steps = halo.distances[index];
            let dark = if halo.is_below[index] && steps <= 6 { 40 / steps } else { 0 };
            [blue - dark, green - dark, red - dark, alpha]
        };
        assert_eq!(extent(&halo, shadow), [0, 6]);
        assert_eq!(extent(&halo, |_, pixel| pixel), [0, 0]);
    }

    #[test]
    fn an_even_change_is_no_shadow() {
        let halo = Halo::new(&letter(), WIDTH, 12);
        assert_eq!(extent(&halo, |_, pixel| pixel.map(|channel| channel - 20)), [0, 0]);
    }
}
