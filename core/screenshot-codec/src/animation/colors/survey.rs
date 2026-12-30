//! Finds the pixels that need another color, and counts the colors they need.

use std::cmp::Reverse;
use std::ops::Range;

use screenshot_image::{Image, Pixel, parallel};

use super::Limits;
use super::around::{Around, GRAIN, SMOOTH};
use super::color::{ColorMap, Rgb, distance, lab, pack, visible_color};
use super::histogram::{Histogram, Point, Tally};
use crate::animation::area::{Area, Bounds};

/// Pixels that are worth a thread, and the most parts a picture is divided into.
const SHARE: usize = 1 << 15;
const PARTS: usize = 8;

/// Different colors of flat areas that are counted at a time.
const MOST_FLAT: usize = 2048;

/// Between two changes, pixels that could stay do so only if there are that many in a row. The interruption takes more
/// room than a few pixels, and so close to a real change they are most likely a part of it.
const CALM: usize = 16;

/// A new picture and the one before.
#[derive(Clone, Copy)]
pub(in crate::animation) struct View<'a> {
    pub picture: Image<'a>,
    pub before: &'a [Pixel],
    /// Nothing has changed outside.
    pub area: Area,
    pub limits: Limits,
}

/// What a pixel has to become.
#[derive(Clone, Copy)]
pub(in crate::animation) struct Change {
    pub color: Rgb,
    /// See `Around`.
    pub contrast: u8,
    pub is_flat: bool,
    /// What is shown is so close to it that it could stay.
    is_close: bool,
}

impl Change {
    /// Whether small differences are easy to see here.
    pub(super) fn is_smooth(&self) -> bool {
        self.contrast <= SMOOTH || self.is_flat
    }

    /// Whether this is a part of text or an edge.
    pub(super) fn is_sharp(&self) -> bool {
        self.contrast > GRAIN && !self.is_flat
    }

    /// Whether this is something in between: the grain of a photo, or what compression has left around text.
    fn is_grainy(&self) -> bool {
        !self.is_smooth() && !self.is_sharp()
    }
}

impl View<'_> {
    /// Finds out what the pixels in a row of the area have to become, or that they can stay. `shown` is the whole row
    /// of the screen.
    pub(in crate::animation) fn changes(&self, y: usize, shown: &[Pixel], changes: &mut Vec<Option<Change>>) {
        let around = Around::new(&self.picture, y);
        let width = self.picture.width();
        let (row, before) = (self.picture.row(y), &self.before[y * width..][..width]);
        changes.clear();
        changes.extend((self.area.x..self.area.right()).map(|x| {
            // Never touches what is the same in the pictures, even if the color could be better. It would flicker.
            let is_same = shown[x][3] != 0 && row[x] == before[x];
            if is_same { None } else { self.change(&around, x, row[x], shown[x]) }
        }));
        if self.limits.smooth == 0 {
            return;
        }
        let is_needed = |change: &Option<Change>| change.is_some_and(|change| !change.is_close);
        let (mut end, width) = (0, changes.len());
        for run in changes.chunk_by_mut(|one, other| is_needed(one) == is_needed(other)) {
            let start = end;
            end += run.len();
            // Outside of the area nothing changes, so what is at its borders is not between two changes.
            let is_calm = run.len() >= CALM || start == 0 || end == width;
            if is_calm && !is_needed(&run[0]) {
                run.fill(None);
            }
        }
    }

    fn change(&self, around: &Around<'_>, x: usize, pixel: Pixel, shown: Pixel) -> Option<Change> {
        let color = visible_color(pixel)?;
        let mut change = Change { color, contrast: around.contrast(x), is_flat: around.is_flat(x), is_close: false };
        if shown[3] != 0 {
            let old = [shown[2], shown[1], shown[0]];
            if old == color {
                return None;
            }
            // In a movie, text changes a little again and again although it stays where it is.
            let tolerance = if change.is_smooth() { self.limits.smooth } else { 4 * self.limits.busy };
            change.is_close = tolerance > 0 && distance(lab(old), lab(color)) <= tolerance;
        }
        Some(change)
    }
}

/// The pixels that need another color.
pub(in crate::animation) struct Survey {
    pub histogram: Histogram,
    /// The colors that areas and lines have.
    flat: ColorMap<Tally>,
    pub bounds: Bounds,
    pub count: usize,
    /// How many of the pixels are a part of grain.
    pub grain: usize,
}

impl Survey {
    /// `shown` is what is on the screen now.
    pub(in crate::animation) fn new(view: &View<'_>, shown: &[Pixel]) -> Self {
        let area = view.area;
        // The parts depend on nothing but the size, so the result is the same on every computer.
        let count = (area.size() / SHARE).clamp(1, PARTS);
        let rows = area.height.div_ceil(count);
        let mut parts: Vec<Option<Self>> = (0..count).map(|_| None).collect();
        let workers = parallel::workers(area.size(), SHARE).min(count);
        parallel::for_each(workers, parts.iter_mut().enumerate(), || {
            move |(index, part): (usize, &mut Option<Self>)| {
                let first = area.y + index * rows;
                *part = Some(Self::of_rows(view, shown, first..area.bottom().min(first + rows)));
            }
        });
        parts.into_iter().flatten().reduce(Self::joined).unwrap_or_else(Self::empty)
    }

    fn empty() -> Self {
        Self { histogram: Histogram::default(), flat: ColorMap::default(), bounds: Bounds::NOTHING, count: 0, grain: 0 }
    }

    fn of_rows(view: &View<'_>, shown: &[Pixel], rows: Range<usize>) -> Self {
        let (width, area) = (view.picture.width(), view.area);
        let mut survey = Self::empty();
        let mut changes = Vec::with_capacity(area.width);
        for y in rows {
            view.changes(y, &shown[y * width..][..width], &mut changes);
            let (mut color, mut tally) = (Rgb::default(), Tally::default());
            for change in changes.iter().flatten() {
                if change.color != color {
                    survey.add(color, tally);
                    (color, tally) = (change.color, Tally::default());
                }
                tally.count += 1;
                tally.soft += u32::from((1..=SMOOTH).contains(&change.contrast));
                tally.sharp += u32::from(change.is_sharp());
                tally.flat += u32::from(change.is_flat);
                survey.grain += usize::from(change.is_grainy());
            }
            survey.add(color, tally);
            let first = changes.iter().position(Option::is_some);
            let last = changes.iter().rposition(Option::is_some);
            if let (Some(first), Some(last)) = (first, last) {
                survey.bounds.add(y, area.x + first..area.x + last + 1);
            }
        }
        survey
    }

    /// Adds some pixels of the same color.
    fn add(&mut self, color: Rgb, tally: Tally) {
        if tally.count == 0 {
            return;
        }
        self.count += tally.count as usize;
        self.histogram.add(color, tally);
        if tally.flat > 0 {
            self.flat.entry(pack(color)).or_default().join(tally);
        } else if let Some(all) = self.flat.get_mut(&pack(color)) {
            all.join(tally);
        }
        if self.flat.len() > MOST_FLAT {
            let mut flat: Vec<(u32, Tally)> = self.flat.drain().collect();
            flat.sort_unstable_by_key(|(color, tally)| (Reverse(tally.flat), *color));
            flat.truncate(MOST_FLAT / 2);
            self.flat.extend(flat);
        }
    }

    fn joined(mut self, other: Self) -> Self {
        self.histogram.join(other.histogram);
        for (color, tally) in other.flat {
            self.flat.entry(color).or_default().join(tally);
        }
        self.bounds.join(other.bounds);
        self.count += other.count;
        self.grain += other.grain;
        self
    }

    /// The colors of flat areas, those with the most flat pixels first. The steps of a gradient do not count, unless
    /// there are only a few of them, and neither do colors that are flat only by chance.
    pub(super) fn flat_colors(&self) -> Vec<Point> {
        let few = (self.count / 16_384).max(8);
        let many = self.count / 128;
        let mut colors: Vec<(u32, Point)> = self
            .flat
            .iter()
            .map(|(key, tally)| {
                let [_, color @ ..] = key.to_be_bytes();
                (tally.flat, Point::new(color, *tally))
            })
            .filter(|(flat, point)| {
                let flat = *flat as usize;
                flat >= few && flat * 2 >= point.count as usize && (flat >= many || !point.is_soft)
            })
            .collect();
        colors.sort_unstable_by_key(|(flat, point)| (Reverse(*flat), point.color));
        colors.into_iter().map(|(_, point)| point).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHITE: Pixel = [255; 4];
    const NOTHING: Pixel = [0; 4];

    /// Looks at the whole picture with nothing on the screen yet.
    fn survey(width: usize, height: usize, color: impl Fn(usize, usize) -> Pixel) -> Survey {
        let pixels: Vec<Pixel> = (0..width * height).map(|index| color(index % width, index / width)).collect();
        let empty = vec![NOTHING; pixels.len()];
        let picture = Image::new(pixels.as_flattened(), width, height, width * 4).unwrap();
        let view = View { picture, before: &empty, area: Area::whole(width, height), limits: Limits::new(1.0) };
        Survey::new(&view, &empty)
    }

    /// Which pixels of a row need another color.
    fn changed(after: &[Pixel], before: &[Pixel], shown: &[Pixel], quality: f64) -> Vec<usize> {
        let width = after.len();
        let picture = Image::new(after.as_flattened(), width, 1, width * 4).unwrap();
        let view = View { picture, before, area: Area::whole(width, 1), limits: Limits::new(quality) };
        let mut changes = Vec::new();
        view.changes(0, shown, &mut changes);
        (0..width).filter(|x| changes[*x].is_some()).collect()
    }

    #[test]
    fn frequent_flat_colors_come_first() {
        let survey = survey(200, 100, |x, y| match (x, y) {
            (20..60, 10..30) => [30, 120, 200, 255],
            (.., 50) => [204, 204, 204, 255],
            // An icon with many colors.
            (150..160, 80..90) => [x as u8, y as u8, (x * y) as u8, 255],
            // Dots.
            (100..140, 60..70) if x % 2 == y % 2 => [90, 90, 90, 255],
            _ => WHITE,
        });
        assert_eq!(survey.count, 200 * 100);
        assert_eq!(survey.bounds.area(), Some(Area::whole(200, 100)));
        let colors: Vec<Rgb> = survey.flat_colors().iter().map(|point| point.color).collect();
        assert_eq!(colors, [[255, 255, 255], [200, 120, 30], [204, 204, 204]]);
    }

    #[test]
    fn only_wide_steps_of_a_gradient_are_flat() {
        let narrow = survey(256, 200, |x, y| [(x / 2) as u8, (y / 2) as u8, 100, 255]);
        assert!(narrow.flat_colors().is_empty());
        assert!(narrow.histogram.is_soft([100, 40, 50]));
        let wide = survey(256, 200, |x, _| [(x / 32) as u8, 9, 9, 255]);
        assert_eq!(wide.flat_colors().len(), 8);
        assert!(wide.flat_colors().iter().all(|point| point.is_steady && !point.is_soft));
    }

    #[test]
    fn pixels_that_are_the_same_can_stay() {
        let before = [WHITE, WHITE, WHITE, WHITE, NOTHING, WHITE];
        let after = [WHITE, [0, 0, 0, 255], NOTHING, [252, 252, 252, 255], WHITE, WHITE];
        // The third pixel has gone, so whoever calls this has cleared it before. The last one has never been drawn.
        let shown = [[200, 200, 200, 255], WHITE, NOTHING, WHITE, NOTHING, NOTHING];
        assert_eq!(changed(&after, &before, &shown, 1.0), [1, 3, 4, 5]);
    }

    #[test]
    fn small_differences_can_stay_unless_they_are_between_large_ones() {
        let before = [[200, 200, 200, 255]; 60];
        let mut after = [[202, 201, 200, 255]; 60];
        for x in [5, 12, 40] {
            after[x] = [0, 0, 0, 255];
        }
        assert_eq!(changed(&after, &before, &before, 0.8), [5, 6, 7, 8, 9, 10, 11, 12, 40]);
        assert_eq!(changed(&after, &before, &before, 1.0).len(), 60);
    }

    #[test]
    fn many_flat_colors_do_not_hide_the_frequent_ones() {
        // The first half are blocks of 8 × 2 pixels, each with a color of its own.
        let survey = survey(400, 200, |x, y| {
            let [_, a, b, c] = (((y / 2) * 50 + x / 8) as u32).wrapping_mul(0x9E37_79B1).to_be_bytes();
            if y < 100 { [a, b, c, 255] } else { [7, 8, 9, 255] }
        });
        assert!(survey.flat.len() <= MOST_FLAT);
        let most = survey.flat_colors()[0];
        assert_eq!((most.color, most.count), ([9, 8, 7], 400 * 100));
    }
}
