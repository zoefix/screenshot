//! The colors of a frame, and how to get close to all others with them.

use std::array;

use super::color::{ColorMap, Lab, Rgb, distance, lab, pack};

/// One of the 256 places is for the color that is none.
const MOST_COLORS: usize = 255;

/// The order in which the pixels of a tile change to the next color of a mixture: a Bayer matrix, which spreads them as
/// evenly as possible. It repeats often enough for LZW, and is always at the same place, so nothing flickers.
const RANKS: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];
const TILE: usize = 16;

/// Colors to choose from for a mixture.
const CANDIDATES: usize = 8;

/// The square of the distance from which on single pixels stand out, about 18 levels of grey.
const FAR: u32 = 123 * 123;

pub(in crate::animation) struct Palette {
    colors: Vec<Rgb>,
    /// How many of them, at the beginning, are those of flat areas.
    flat: usize,
    /// How many of them, at the beginning, are in the order of how frequent they are.
    ranked: usize,
    /// The colors in Oklab, axis by axis, which is what vector instructions like best.
    axes: [Vec<i32>; 3],
    places: ColorMap<u8>,
}

/// Which color of the palette belongs to each rank.
pub(super) type Mixture = [u8; TILE];

pub(super) fn rank(x: usize, y: usize) -> usize {
    usize::from(RANKS[y % 4][x % 4])
}

impl Palette {
    pub(in crate::animation) fn new(mut colors: Vec<Rgb>, flat: usize) -> Self {
        colors.truncate(MOST_COLORS);
        let labs: Vec<Lab> = colors.iter().map(|color| lab(*color)).collect();
        let axes = array::from_fn(|axis| labs.iter().map(|lab| lab[axis]).collect());
        // The first of several that are the same wins.
        let places = colors.iter().enumerate().rev().map(|(index, color)| (pack(*color), index as u8)).collect();
        Self { colors, flat, ranked: flat, axes, places }
    }

    /// The same palette when not only the flat colors are in the order of how frequent they are, but all of them.
    pub(super) fn ranked(self) -> Self {
        Self { ranked: self.colors.len(), ..self }
    }

    pub(in crate::animation) fn colors(&self) -> &[Rgb] {
        &self.colors
    }

    /// The colors that do not belong to flat areas.
    pub(super) fn others(&self) -> &[Rgb] {
        &self.colors[self.flat.min(self.colors.len())..]
    }

    /// The index after the last color, which leaves a pixel as it is.
    pub(in crate::animation) fn transparent(&self) -> u8 {
        self.colors.len() as u8
    }

    /// Where exactly this color is.
    pub(super) fn find(&self, color: Rgb) -> Option<u8> {
        self.places.get(&pack(color)).copied()
    }

    pub(super) fn lab(&self, index: u8) -> Lab {
        array::from_fn(|axis| self.axes[axis][usize::from(index)])
    }

    /// The closest color, and the square of its distance.
    pub(super) fn nearest(&self, goal: Lab) -> (u8, u32) {
        closest(self.ordered(goal, self.colors.len()))
    }

    /// The square of the distance to the closest color of a flat area.
    pub(super) fn distance_to_flat(&self, goal: Lab) -> u32 {
        closest(self.ordered(goal, self.flat)).1
    }

    /// The most frequent color that is close enough, as far as it is known how frequent they are.
    pub(super) fn most_frequent(&self, goal: Lab, tolerance: u32) -> Option<u8> {
        self.ordered(goal, self.ranked).find(|key| key >> 8 <= tolerance).map(|key| key as u8)
    }

    /// The square of the distance of each of the first colors, with the index in the low bits. That makes the smallest
    /// number the closest color.
    fn ordered(&self, [lightness, a, b]: Lab, count: usize) -> impl Iterator<Item = u32> {
        let count = count.min(self.colors.len());
        let square = |one: i32, other: i32| ((one - other) * (one - other)) as u32;
        let [all_lightness, all_a, all_b] = &self.axes;
        let colors = all_lightness[..count].iter().zip(&all_a[..count]).zip(&all_b[..count]).enumerate();
        colors.map(move |(index, ((other_lightness, other_a), other_b))| {
            let distance = square(lightness, *other_lightness) + square(a, *other_a) + square(b, *other_b);
            (distance << 8) | index as u32
        })
    }

    /// Up to `shades` colors that look like `goal` from afar, from dark to light. The first one is the closest, and
    /// each of the others makes up for what the ones before are off.
    pub(super) fn mixture(&self, goal: Lab, shades: usize) -> Mixture {
        let candidates = self.candidates(goal);
        let shades = shades.clamp(1, TILE);
        let mut mixture = [0; TILE];
        let Some(&farthest) = candidates.last() else { return mixture };
        // A goal beyond all colors can never be reached. Without a limit ever stranger ones would be tried.
        let limit = (farthest >> 8).isqrt() as i32 + 1;
        let mut error = [0; 3];
        for shade in &mut mixture[..shades] {
            let wanted: Lab = array::from_fn(|axis| goal[axis] + error[axis]);
            let best = candidates.iter().map(|key| *key as u8).min_by_key(|index| distance(self.lab(*index), wanted));
            *shade = best.unwrap_or_default();
            let color = self.lab(*shade);
            error = array::from_fn(|axis| (wanted[axis] - color[axis]).clamp(-limit, limit));
        }
        mixture[..shades].sort_unstable_by_key(|index| (self.lab(*index), *index));
        array::from_fn(|rank| mixture[rank * shades / TILE])
    }

    /// The closest colors, as far as they do not stand out next to each other.
    fn candidates(&self, goal: Lab) -> Vec<u32> {
        let mut colors: Vec<u32> = self.ordered(goal, self.colors.len()).collect();
        if colors.len() > CANDIDATES {
            colors.select_nth_unstable(CANDIDATES - 1);
            colors.truncate(CANDIDATES);
        }
        colors.sort_unstable();
        let nearest = colors.first().map_or(0, |key| key >> 8);
        colors.retain(|key| key >> 8 <= FAR.max(9 * nearest));
        colors
    }
}

/// Takes apart the smallest number. Without any, everything is as far away as can be.
fn closest(ordered: impl Iterator<Item = u32>) -> (u8, u32) {
    let nearest = ordered.fold(u32::MAX, u32::min);
    (nearest as u8, nearest >> 8)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn greys(levels: &[u8]) -> Palette {
        Palette::new(levels.iter().map(|level| [*level; 3]).collect(), 0)
    }

    #[test]
    fn finds_colors_exactly_or_nearly() {
        let palette = Palette::new(vec![[255; 3], [0; 3], [200, 30, 30], [0; 3], [30, 30, 200]], 2);
        assert_eq!(
            (palette.find([0; 3]), palette.find([200, 30, 30]), palette.find([200, 30, 31])),
            (Some(1), Some(2), None)
        );
        assert_eq!(palette.nearest(lab([255; 3])), (0, 0));
        assert_eq!(palette.nearest(lab([190, 40, 20])).0, 2);
        assert_eq!(palette.nearest(lab([20, 10, 240])).0, 4);
        assert_eq!(palette.distance_to_flat(lab([190, 40, 20])), distance(lab([255; 3]), lab([190, 40, 20])));
        assert_eq!(palette.distance_to_flat(lab([60, 0, 0])), distance(lab([0; 3]), lab([60, 0, 0])));
        assert_eq!((palette.transparent(), palette.others().len()), (5, 3));
        let tolerance = distance(lab([200, 30, 30]), lab([190, 40, 20]));
        assert_eq!(palette.most_frequent(lab([190, 40, 20]), tolerance), None);
        assert_eq!(palette.ranked().most_frequent(lab([190, 40, 20]), tolerance), Some(2));

        let far = Palette::new(vec![[9; 3]], 0).distance_to_flat(lab([9; 3]));
        assert!(far > distance(lab([0; 3]), lab([255; 3])), "there is none");
    }

    #[test]
    fn agrees_with_a_slow_search() {
        let color = |seed: u32| {
            let [red, green, blue, _] = seed.wrapping_mul(0x9E37_79B1).to_be_bytes();
            [red, green, blue]
        };
        let palette = Palette::new((0..300).map(color).collect(), 0);
        assert_eq!(palette.colors().len(), MOST_COLORS);
        for goal in (1000..2000).map(color) {
            let (index, error) = palette.nearest(lab(goal));
            let distances = palette.colors().iter().map(|other| distance(lab(*other), lab(goal)));
            assert_eq!(error, distances.min().unwrap());
            assert_eq!(error, distance(palette.lab(index), lab(goal)));
        }
    }

    #[test]
    fn a_mixture_has_the_color_on_average() {
        let palette = greys(&[0, 90, 100, 110, 120, 255]);
        for level in 91..120 {
            let goal = lab([level; 3]);
            for (shades, tolerance) in [(16, 3), (4, 10)] {
                let mixture = palette.mixture(goal, shades);
                let sum: i32 = mixture.iter().map(|index| palette.lab(*index)[0]).sum();
                assert!((sum / 16 - goal[0]).abs() <= tolerance, "{level} with {shades}: {mixture:?}");
                assert!(mixture.is_sorted());
                assert!(mixture.iter().all(|index| (1..=4).contains(index)), "nothing that stands out");
            }
        }
    }

    #[test]
    fn a_mixture_of_what_cannot_be_reached_stays_close() {
        let palette = greys(&[90, 100, 110]);
        assert_eq!(palette.mixture(lab([130; 3]), 16), [2; 16]);
        assert_eq!(palette.mixture(lab([100; 3]), 16), [1; 16]);
        assert_eq!(greys(&[]).mixture(lab([100; 3]), 16), [0; 16]);
    }

    #[test]
    fn every_rank_occurs_once_in_a_tile() {
        let mut ranks: Vec<usize> = (0..16).map(|index| rank(index % 4 + 400, index / 4 + 20)).collect();
        ranks.sort_unstable();
        assert_eq!(ranks, (0..16).collect::<Vec<_>>());
    }
}
