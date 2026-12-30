//! Counts colors. Takes little memory, however many there are.

use std::cmp::Reverse;
use std::mem;

use super::color::{ColorMap, Lab, Rgb, lab, pack};

/// Colors that are told apart. When there are more, similar ones are counted together.
const MOST: usize = 8192;

#[derive(Default)]
pub(in crate::animation) struct Histogram {
    /// By the packed color, without the low bits of its channels.
    bins: ColorMap<Bin>,
    /// How many low bits of every channel are left out.
    ignored: u32,
}

/// How many pixels have a color, and what they are a part of.
#[derive(Default, Clone, Copy)]
pub(super) struct Tally {
    pub count: u32,
    /// Something smooth: the pixels next to it differ, but only a little.
    pub soft: u32,
    /// Text or an edge.
    pub sharp: u32,
    /// An area or a line.
    pub flat: u32,
}

#[derive(Default, Clone, Copy)]
struct Bin {
    tally: Tally,
    /// Sums of the low bits that are left out: blue, green and red.
    low: [u32; 3],
}

/// A color, or the average of similar ones.
#[derive(Clone, Copy)]
pub(super) struct Point {
    pub color: Rgb,
    pub lab: Lab,
    pub count: u32,
    /// Belongs to a gradient.
    pub is_soft: bool,
    /// Belongs to text and edges, where small differences are hard to see.
    pub is_sharp: bool,
    /// Nearly always a part of areas and lines. Such a color is there on purpose, and not what compression has left.
    pub is_steady: bool,
}

impl Histogram {
    pub(super) fn add(&mut self, color: Rgb, tally: Tally) {
        self.insert(pack(color), 0, Bin { tally, low: [0; 3] });
    }

    pub(super) fn join(&mut self, other: Self) {
        for (key, bin) in other.bins {
            self.insert(key, other.ignored, bin);
        }
    }

    /// Adds a bin that has been made with some low bits left out.
    ///
    /// How many are left out in the end depends on nothing but the colors, not on the order in which they come.
    fn insert(&mut self, key: u32, ignored: u32, bin: Bin) {
        loop {
            if self.ignored >= ignored {
                let (key, bin) = coarser(key, bin, ignored, self.ignored);
                if self.bins.len() < MOST || self.bins.contains_key(&key) {
                    self.bins.entry(key).or_default().join(bin);
                    return;
                }
            }
            self.coarsen();
        }
    }

    /// Leaves out another bit. With four of them there are never too many bins.
    fn coarsen(&mut self) {
        let before = self.ignored;
        self.ignored += 1;
        for (key, bin) in mem::take(&mut self.bins) {
            let (key, bin) = coarser(key, bin, before, self.ignored);
            self.bins.entry(key).or_default().join(bin);
        }
    }

    /// Whether a color belongs to a gradient.
    pub(super) fn is_soft(&self, color: Rgb) -> bool {
        let (key, _) = coarser(pack(color), Bin::default(), 0, self.ignored);
        self.bins.get(&key).is_some_and(|bin| bin.tally.is_soft())
    }

    /// All colors, the most frequent first.
    pub(super) fn points(&self) -> Vec<Point> {
        let point = |(&key, bin): (&u32, &Bin)| Point::new(bin.color(key, self.ignored), bin.tally);
        let mut points: Vec<Point> = self.bins.iter().map(point).collect();
        points.sort_unstable_by_key(|point| (Reverse(point.count), point.color));
        points
    }
}

impl Tally {
    pub(super) fn join(&mut self, other: Self) {
        self.count = self.count.saturating_add(other.count);
        self.soft = self.soft.saturating_add(other.soft);
        self.sharp = self.sharp.saturating_add(other.sharp);
        self.flat = self.flat.saturating_add(other.flat);
    }

    fn is_soft(&self) -> bool {
        self.soft > self.count / 2
    }
}

impl Bin {
    fn join(&mut self, other: Self) {
        self.tally.join(other.tally);
        for (low, other) in self.low.iter_mut().zip(other.low) {
            *low = low.saturating_add(other);
        }
    }

    /// The average of all pixels.
    fn color(&self, key: u32, ignored: u32) -> Rgb {
        let [_, red, green, blue] = key.to_be_bytes();
        let [low_blue, low_green, low_red] = self.low;
        let count = self.tally.count.max(1);
        let channel = |high: u8, low: u32| {
            let level = (u32::from(high) << ignored) + low.saturating_add(count / 2) / count;
            level.min(255) as u8
        };
        [channel(red, low_red), channel(green, low_green), channel(blue, low_blue)]
    }
}

impl Point {
    pub(super) fn new(color: Rgb, tally: Tally) -> Self {
        let Tally { count, sharp, flat, .. } = tally;
        let is_steady = u64::from(flat) * 4 >= u64::from(count) * 3;
        Self { color, lab: lab(color), count, is_soft: tally.is_soft(), is_sharp: sharp > count / 2, is_steady }
    }
}

/// The key and the bin with `to` instead of `from` low bits left out.
fn coarser(key: u32, mut bin: Bin, from: u32, to: u32) -> (u32, Bin) {
    let more = to - from;
    for (channel, low) in bin.low.iter_mut().enumerate() {
        let lost = (key >> (8 * channel)) & ((1 << more) - 1);
        *low = low.saturating_add((lost << from).saturating_mul(bin.tally.count));
    }
    ((key >> more) & (0x0001_0101 * (0xFF >> more)), bin)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tally(count: u32) -> Tally {
        Tally { count, ..Tally::default() }
    }

    #[test]
    fn counts_exactly_as_long_as_there_is_room() {
        let mut histogram = Histogram::default();
        histogram.add([255, 0, 7], tally(3));
        histogram.add([255, 0, 8], tally(40));
        histogram.add([255, 0, 7], tally(2));
        let counts: Vec<_> = histogram.points().iter().map(|point| (point.color, point.count)).collect();
        assert_eq!(counts, [([255, 0, 8], 40), ([255, 0, 7], 5)]);
    }

    #[test]
    fn counts_similar_colors_together_when_there_are_too_many() {
        // Every color of a cube with sides of 48.
        let colors = || (0..48_u8).flat_map(|r| (0..48).flat_map(move |g| (0..48).map(move |b| [r + 200, g + 100, b])));
        let mut histogram = Histogram::default();
        for color in colors() {
            histogram.add(color, tally(2));
        }
        assert_eq!((histogram.ignored, histogram.bins.len()), (2, 12 * 12 * 12));
        for point in histogram.points() {
            let [red, green, blue] = point.color;
            assert_eq!(point.count, 128);
            // The average of 0, 1, 2 and 3, rounded.
            assert_eq!([red % 4, green % 4, blue % 4], [2, 2, 2]);
        }
    }

    #[test]
    fn the_order_makes_no_difference() {
        let mut colors: Vec<Rgb> = (0..30_000_u32)
            .map(|index| {
                let [_, red, green, blue] = index.wrapping_mul(0x9E37_79B1).to_be_bytes();
                [red, green / 3, blue / 2]
            })
            .collect();
        let count = |colors: &[Rgb], parts: usize| {
            let parts = colors.chunks(colors.len().div_ceil(parts)).map(|part| {
                let mut histogram = Histogram::default();
                part.iter().for_each(|&color| histogram.add(color, tally(1)));
                histogram
            });
            let mut whole = Histogram::default();
            parts.for_each(|part| whole.join(part));
            whole.points().iter().map(|point| (point.color, point.count)).collect::<Vec<_>>()
        };
        let once = count(&colors, 1);
        assert!(once.len() <= MOST);
        assert!(count(&colors, 7) == once);
        colors.reverse();
        assert!(count(&colors, 3) == once);
    }

    #[test]
    fn knows_what_the_pixels_of_a_color_are_part_of() {
        let mut histogram = Histogram::default();
        histogram.add([9, 9, 9], Tally { count: 100, soft: 50, sharp: 51, flat: 75 });
        histogram.add([8, 8, 8], Tally { count: 60, soft: 40, sharp: 20, flat: 50 });
        histogram.add([8, 8, 8], Tally { count: 40, soft: 11, sharp: 29, flat: 24 });
        let points = histogram.points();
        assert_eq!(points[0].color, [8, 8, 8]);
        assert_eq!((points[0].is_soft, points[0].is_sharp, points[0].is_steady), (true, false, false));
        assert_eq!((points[1].is_soft, points[1].is_sharp, points[1].is_steady), (false, true, true));
        assert!(histogram.is_soft([8, 8, 8]) && !histogram.is_soft([9, 9, 9]));
        assert!(!histogram.is_soft([7, 7, 7]), "it does not occur");
    }
}
