//! Chooses the colors of a palette.
//!
//! The colors of flat areas come first, exactly as they are. All others are divided into groups like Wu does it, and
//! the groups are refined with k-means, both in Oklab. A palette that is good enough is used again, and a new one
//! begins with the last one when that comes close: the less colors change from frame to frame, the calmer it looks.
//!
//! Recordings have been compressed as a video, which surrounds every color with others that nearly look like it. Below
//! the best quality these do not get a place of their own, so that areas are flat again and text has clear edges.

use std::array;
use std::ops::Range;

use super::Limits;
use super::color::{Rgb, distance, lab};
use super::histogram::Point;
use super::palette::Palette;
use super::survey::Survey;

/// The square of the distance of a level of grey. Colors that close to each other look the same.
const SAME: u32 = 6 * 6;

/// A color that occurs this many times as often as another one makes up for it.
const RARE: u32 = 8;

/// There is a photo in a picture if at least one of this many pixels is a part of grain.
const PHOTO: usize = 12;

/// How often the groups are refined.
const ROUNDS: usize = 3;

/// The colors that the pixels of a frame need.
pub(in crate::animation) struct Needs {
    /// Those of flat areas, the most frequent first.
    flat: Vec<Point>,
    /// All others, the most frequent first.
    others: Vec<Point>,
    /// How many pixels there are.
    count: usize,
    /// How many colors a new palette may have.
    most: usize,
}

impl Needs {
    pub(in crate::animation) fn new(survey: &Survey, limits: &Limits) -> Self {
        // For a few pixels a large palette would take more room than the pixels.
        let most = limits.colors.min(16 + survey.count / 3);
        let mut flat: Vec<Point> = Vec::new();
        for point in survey.flat_colors() {
            if flat.len() == most * 3 / 4 {
                break;
            }
            if !flat.iter().any(|other| other.absorbs(&point, limits.smooth)) {
                flat.push(point);
            }
        }
        let known = Palette::new(colors(&flat), flat.len());
        let mut others = survey.histogram.points();
        others.retain(|point| known.find(point.color).is_none());
        // Without a photo, everything that is not smooth is text, an edge, or what compression has left around them.
        if survey.grain * PHOTO < survey.count {
            others.iter_mut().for_each(|point| point.is_sharp |= !point.is_soft);
        }
        Self { flat, others, count: survey.count, most }
    }

    /// Whether a palette has all flat colors, and something close enough to all others.
    pub(in crate::animation) fn are_met_by(&self, palette: &Palette, limits: &Limits) -> bool {
        let is_there = |point: &Point| {
            palette.find(point.color).is_some() || (limits.smooth > 0 && palette.nearest(point.lab).1 <= limits.smooth)
        };
        if !self.flat.iter().all(is_there) {
            return false;
        }
        let mut missed = 0;
        for point in &self.others {
            let (_, error) = palette.nearest(point.lab);
            if error > point.tolerance(limits).max(4 * limits.reuse) {
                return false;
            }
            if error > limits.reuse {
                missed += point.count as usize;
            }
        }
        missed * 32 <= self.count
    }

    /// Makes a palette. `recent` is the one before.
    pub(in crate::animation) fn palette(mut self, limits: &Limits, recent: Option<&Palette>) -> Palette {
        if let Some(palette) = self.exact(limits, recent) {
            return palette;
        }
        let flat = self.flat.len();
        let known = Palette::new(colors(&self.flat), flat);
        self.others.retain(|point| known.nearest(point.lab).1 > point.tolerance(limits).max(SAME));
        let room = self.most - flat;
        let mut colors = known.colors().to_vec();
        colors.extend(split(&mut self.others, room));
        let error = refine(&self.others, &mut colors, flat);
        if let Some(recent) = recent {
            let mut old = known.colors().to_vec();
            old.extend(recent.others().iter().take(room));
            if !old.is_empty() && refine(&self.others, &mut old, flat) <= error + error / 8 {
                colors = old;
            }
        }
        for _ in 0..ROUNDS {
            refine(&self.others, &mut colors, flat);
        }
        Palette::new(colors, flat)
    }

    /// Takes flat colors from the last palette if they are within the tolerance. So an area does not change its color
    /// just because something else has changed.
    fn keep(&mut self, recent: &Palette, tolerance: u32) {
        for index in 0..self.flat.len() {
            let (place, error) = recent.nearest(self.flat[index].lab);
            if error > tolerance {
                continue;
            }
            let color = recent.colors()[usize::from(place)];
            if self.flat.iter().all(|point| point.color != color) {
                self.flat[index] = Point { color, lab: lab(color), ..self.flat[index] };
            }
        }
    }

    /// Makes a palette with all colors, if there is room for them. Those that make up for each other count once.
    pub(in crate::animation) fn exact(&mut self, limits: &Limits, recent: Option<&Palette>) -> Option<Palette> {
        if let Some(recent) = recent
            && limits.smooth > 0
        {
            self.keep(recent, limits.smooth);
        }
        let mut found = self.flat.clone();
        for point in &self.others {
            if found.iter().any(|other| other.absorbs(point, point.tolerance(limits))) {
                continue;
            }
            if found.len() == self.most {
                return None;
            }
            found.push(*point);
        }
        Some(Palette::new(colors(&found), self.flat.len()).ranked())
    }
}

fn colors(points: &[Point]) -> Vec<Rgb> {
    points.iter().map(|point| point.color).collect()
}

impl Point {
    /// Grows with the number of pixels, but slower: small things with colors of their own must not lose them to a large
    /// background.
    fn weight(&self) -> u32 {
        (u64::from(self.count) * 256).isqrt() as u32
    }

    /// How far off its color may be.
    fn tolerance(&self, limits: &Limits) -> u32 {
        if self.is_sharp { limits.busy } else { limits.smooth }
    }

    /// Whether this color makes up for one that does not occur more often. The steps of a gradient are as close to each
    /// other as what compression leaves, but they all are frequent and steady. Without them there would be bands.
    fn absorbs(&self, other: &Self, tolerance: u32) -> bool {
        let apart = distance(self.lab, other.lab);
        let is_minor = apart <= SAME || other.count <= self.count / RARE || !other.is_steady;
        tolerance > 0 && apart <= tolerance && is_minor
    }
}

/// Points that share a color.
struct Group {
    points: Range<usize>,
    /// The sum of the squared distances to the middle, and the axis that contributes most to it.
    spread: f64,
    axis: usize,
}

/// Divides points into up to `count` groups, and returns the average color of each.
fn split(points: &mut [Point], count: usize) -> Vec<Rgb> {
    if points.is_empty() || count == 0 {
        return Vec::new();
    }
    let mut groups = vec![Group::new(points, 0..points.len())];
    while groups.len() < count {
        let candidates = groups.iter().enumerate().filter(|(_, group)| group.points.len() > 1 && group.spread > 0.0);
        let widest = candidates.max_by(|(_, one), (_, other)| one.spread.total_cmp(&other.spread));
        let Some((index, _)) = widest else { break };
        let halves = groups.swap_remove(index).halves(points);
        groups.extend(halves);
    }
    groups.iter().filter_map(|group| Sum::of(&points[group.points.clone()]).color()).collect()
}

impl Group {
    fn new(points: &[Point], range: Range<usize>) -> Self {
        let mut total = 0.0;
        let (mut sums, mut squares) = ([0.0; 3], [0.0; 3]);
        for point in &points[range.clone()] {
            let weight = f64::from(point.weight());
            total += weight;
            for axis in 0..3 {
                let value = f64::from(point.lab[axis]);
                sums[axis] += weight * value;
                squares[axis] += weight * value * value;
            }
        }
        let spreads: [f64; 3] = array::from_fn(|axis| squares[axis] - sums[axis] * sums[axis] / total);
        let axis = (0..3).max_by(|one, other| spreads[*one].total_cmp(&spreads[*other])).unwrap_or(0);
        Self { points: range, spread: spreads.iter().sum(), axis }
    }

    /// Cuts the group in two where that leaves the smallest spread. It needs at least two points.
    fn halves(self, points: &mut [Point]) -> [Self; 2] {
        let Self { points: Range { start, end }, axis, .. } = self;
        let group = &mut points[start..end];
        group.sort_unstable_by_key(|point| (point.lab[axis], point.color));
        let moment = |point: &Point| {
            let weight = f64::from(point.weight());
            (weight, weight * f64::from(point.lab[axis]))
        };
        let (weight, sum) = group.iter().map(moment).fold((0.0, 0.0), |all, one| (all.0 + one.0, all.1 + one.1));
        let mut before = (0.0, 0.0);
        let mut best = (f64::MIN, start + 1);
        for (index, point) in group[..group.len() - 1].iter().enumerate() {
            let one = moment(point);
            before = (before.0 + one.0, before.1 + one.1);
            let after = (weight - before.0, sum - before.1);
            // The larger this is, the smaller is the spread that is left.
            let gain = before.1 * before.1 / before.0 + after.1 * after.1 / after.0;
            if gain > best.0 {
                best = (gain, start + index + 1);
            }
        }
        [Self::new(points, start..best.1), Self::new(points, best.1..end)]
    }
}

/// Moves every color except the first `fixed` ones to the middle of the points that are closest to it. Returns how far
/// off all points were before.
fn refine(points: &[Point], colors: &mut [Rgb], fixed: usize) -> u64 {
    let palette = Palette::new(colors.to_vec(), fixed);
    let mut sums = vec![Sum::default(); colors.len()];
    let mut errors = Vec::with_capacity(points.len());
    for (index, point) in points.iter().enumerate() {
        let (color, distance) = palette.nearest(point.lab);
        sums[usize::from(color)].add(point);
        errors.push((u64::from(distance) * u64::from(point.weight()), index));
    }
    let total = errors.iter().map(|(error, _)| error).sum();
    let mut idle = Vec::new();
    for (color, sum) in colors.iter_mut().zip(&sums).skip(fixed) {
        match sum.color() {
            Some(middle) => *color = middle,
            None => idle.push(color),
        }
    }
    // Colors that no point needs go where they are missed most.
    if !idle.is_empty() {
        errors.sort_unstable_by(|one, other| other.cmp(one));
        for (color, (_, index)) in idle.into_iter().zip(errors) {
            *color = points[index].color;
        }
    }
    total
}

/// Adds up points, to find their middle.
#[derive(Default, Clone, Copy)]
struct Sum {
    channels: [u64; 3],
    weight: u64,
}

impl Sum {
    fn of(points: &[Point]) -> Self {
        let mut sum = Self::default();
        points.iter().for_each(|point| sum.add(point));
        sum
    }

    fn add(&mut self, point: &Point) {
        let weight = u64::from(point.weight());
        self.weight += weight;
        for (sum, channel) in self.channels.iter_mut().zip(point.color) {
            *sum += weight * u64::from(channel);
        }
    }

    fn color(&self) -> Option<Rgb> {
        let Self { channels, weight } = *self;
        (weight > 0).then(|| channels.map(|sum| ((sum + weight / 2) / weight) as u8))
    }
}

#[cfg(test)]
mod tests {
    use screenshot_image::{Image, Pixel};

    use super::*;
    use crate::animation::area::Area;
    use crate::animation::colors::View;

    fn point(color: Rgb, count: u32) -> Point {
        Point { color, lab: lab(color), count, is_soft: true, is_sharp: false, is_steady: false }
    }

    fn needs(flat: &[Rgb], others: Vec<Point>, most: usize) -> Needs {
        let flat = flat.iter().map(|color| Point { is_soft: false, is_steady: true, ..point(*color, 1000) }).collect();
        let count = 1000 + others.iter().map(|point| point.count as usize).sum::<usize>();
        Needs { flat, others, count, most }
    }

    /// A color for every number, spread over a part of all colors.
    fn cloud(count: u32) -> Vec<Point> {
        (0..count)
            .map(|index| {
                let [red, green, blue, amount] = index.wrapping_mul(0x9E37_79B1).to_be_bytes();
                point([red / 2 + 60, green / 3 + 20, blue / 2 + 100], 1 + u32::from(amount))
            })
            .collect()
    }

    /// The average distance of all pixels to the closest color, where 1 is the distance between black and white.
    fn average_error(points: &[Point], palette: &Palette) -> f64 {
        let (mut sum, mut count) = (0.0, 0.0);
        for point in points {
            sum += f64::from(palette.nearest(point.lab).1).sqrt() * f64::from(point.count);
            count += f64::from(point.count);
        }
        sum / count / 2048.0
    }

    #[test]
    fn a_few_colors_stay_as_they_are() {
        let limits = Limits::new(1.0);
        let others: Vec<Point> = (0..100).map(|index| point([index, 2 * index, 200], 3)).collect();
        let palette = needs(&[[255; 3], [1, 2, 3]], others.clone(), 255).palette(&limits, None);
        assert_eq!(palette.colors().len(), 102);
        assert_eq!(palette.find([255; 3]), Some(0));
        assert!(others.iter().all(|point| palette.find(point.color).is_some()));
    }

    #[test]
    fn what_compression_leaves_disappears_below_the_best_quality() {
        // White paper and dark ink, and around both what a video makes of them.
        let around = |level: u8, count: u32| {
            (level - 3..level + 3).map(move |level| Point { is_sharp: true, ..point([level, level, level + 2], count) })
        };
        let noise: Vec<Point> = around(250, 60).chain(around(33, 50)).collect();
        let flat = [[253; 3], [34; 3]];
        assert_eq!(needs(&flat, noise.clone(), 255).palette(&Limits::new(0.8), None).colors(), flat);
        assert_eq!(needs(&flat, noise, 255).palette(&Limits::new(1.0), None).colors().len(), 14);
    }

    #[test]
    fn a_little_grain_is_not_a_photo() {
        // White paper with a line, and next to it some columns that are a little darker and not quite even.
        let colors = |columns: usize| {
            const SIDE: usize = 64;
            let pixels: Vec<Pixel> = (0..SIDE * SIDE)
                .map(|index| match (index % SIDE % 16, index / SIDE) {
                    (0, _) => [40, 40, 40, 255],
                    (x, y) if x.is_multiple_of(2) && x <= 2 * columns => {
                        let level = 249 + (y % 2) as u8;
                        [level, level, level, 255]
                    }
                    _ => [255; 4],
                })
                .collect();
            let nothing: Vec<Pixel> = vec![[0; 4]; pixels.len()];
            let picture = Image::new(pixels.as_flattened(), SIDE, SIDE, SIDE * 4).unwrap();
            let limits = Limits::new(0.8);
            let survey =
                Survey::new(&View { picture, before: &nothing, area: Area::whole(SIDE, SIDE), limits }, &nothing);
            assert_eq!(survey.grain, SIDE * SIDE / 16 * columns);
            Needs::new(&survey, &limits).palette(&limits, None).colors().len()
        };
        assert_eq!((colors(1), colors(3)), (2, 3));
    }

    #[test]
    fn the_steps_of_a_gradient_stay_apart() {
        let steps = |is_steady: bool| {
            (0..100).map(|step| Point { is_steady, ..point([90 + step, 70 + step, 40 + step], 500) }).collect()
        };
        let count = |points: Vec<Point>| needs(&[], points, 255).palette(&Limits::new(0.8), None).colors().len();
        assert!(count(steps(true)) >= 50, "{}", count(steps(true)));
        assert!(count(steps(false)) < 50, "{}", count(steps(false)));
    }

    #[test]
    fn an_area_keeps_its_color_from_palette_to_palette() {
        let limits = Limits::new(0.8);
        let first = Palette::new(vec![[253; 3], [30, 30, 32], [200, 40, 40]], 2);
        let second = needs(&[[253, 253, 255], [120; 3], [31; 3]], Vec::new(), 255).palette(&limits, Some(&first));
        assert_eq!(second.colors(), [[253; 3], [120; 3], [30, 30, 32]]);
        let exact = needs(&[[253, 253, 255]], Vec::new(), 255).palette(&Limits::new(1.0), Some(&first));
        assert_eq!(exact.colors(), [[253, 253, 255]]);
    }

    #[test]
    fn many_colors_become_a_good_palette() {
        let (limits, points) = (Limits::new(1.0), cloud(5000));
        let palette = needs(&[[255; 3], [80, 60, 120]], points.clone(), 255).palette(&limits, None);
        assert_eq!(palette.colors().len(), 255);
        assert_eq!(palette.colors()[..2], [[255; 3], [80, 60, 120]], "flat colors stay as they are");
        let error = average_error(&points, &palette);
        assert!(error < 0.02, "{error}");

        // Twice the colors would halve the error only in the best of all cases, and half of them are clearly worse.
        let half = needs(&[], points.clone(), 128).palette(&limits, None);
        assert!(average_error(&points, &half) > error * 1.1);
    }

    #[test]
    fn rare_colors_are_not_forgotten() {
        let mut points: Vec<Point> = (0..4000).map(|index| point([90, 90, (index % 250) as u8], 5000)).collect();
        points.extend((0..1000).map(|index| point([(index % 200) as u8, 100, (index / 200) as u8 * 9], 4000)));
        points.push(point([255, 0, 0], 40));
        let palette = needs(&[], points, 64).palette(&Limits::new(1.0), None);
        let error = palette.nearest(lab([255, 0, 0])).1;
        assert!(f64::from(error).sqrt() / 2048.0 < 0.1, "{error}");
    }

    #[test]
    fn begins_with_the_last_palette_when_it_comes_close() {
        let (limits, points) = (Limits::new(1.0), cloud(3000));
        let first = needs(&[], points.clone(), 200).palette(&limits, None);
        // Nearly the same picture, a little brighter.
        let brighter: Vec<Point> =
            points.iter().map(|old| point(old.color.map(|channel| channel + 1), old.count)).collect();
        let second = needs(&[], brighter, 200).palette(&limits, Some(&first));
        let moved: Vec<f64> =
            second.colors().iter().map(|color| f64::from(first.nearest(lab(*color)).1).sqrt() / 2048.0).collect();
        assert!(moved.iter().sum::<f64>() / 200.0 < 0.01);
        // Something else entirely.
        let other: Vec<Point> = cloud(3000).iter().map(|old| point(old.color.map(|c| 255 - c), old.count)).collect();
        let third = needs(&[], other.clone(), 200).palette(&limits, Some(&first));
        assert!(average_error(&other, &third) < 0.025);
    }

    #[test]
    fn knows_whether_a_palette_is_good_enough() {
        let (limits, points) = (Limits::new(1.0), cloud(200));
        let needs = needs(&[[1, 1, 1]], points.clone(), 255);
        let mut colors: Vec<Rgb> = points.iter().map(|point| point.color).collect();
        assert!(!needs.are_met_by(&Palette::new(colors.clone(), 0), &limits), "a flat color is missing");
        colors.push([1, 1, 1]);
        assert!(needs.are_met_by(&Palette::new(colors.clone(), 0), &limits));
        let far = colors.iter().map(|color| color.map(|channel| channel.saturating_add(40))).chain([[1, 1, 1]]);
        assert!(!needs.are_met_by(&Palette::new(far.collect(), 0), &limits));
    }

    #[test]
    fn finds_the_groups_there_are() {
        let mut points = Vec::new();
        for (red, green) in [(10, 10), (240, 10), (120, 120)] {
            points.extend((0..6).map(|index| point([red + index, green, 30], 50)));
        }
        let mut colors = split(&mut points, 3);
        colors.sort_unstable();
        assert_eq!(colors, [[13, 10, 30], [123, 120, 30], [243, 10, 30]]);
        assert_eq!(split(&mut points, 99).len(), 18, "there are no more points");
        assert!(split(&mut [], 5).is_empty() && split(&mut points, 0).is_empty());
    }
}
