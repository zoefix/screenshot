//! The color of letters on a picture: one that is frequent in the box of the line, rare around it, and drawn in thin
//! strokes all along the line.

use super::region::{Region, paper_ring};
use super::runs::Parts;
use crate::pixel::Pixel;

/// Blue, green and red.
pub(super) type Ink = [f32; 3];

/// Colors are counted in cubes with this many steps to a side. One more on each axis stays empty.
const STEPS: usize = 16;
const SIDE: usize = STEPS + 1;
const STEP: usize = 256 / STEPS;

/// How many colors to look at more closely.
const CANDIDATES: usize = 6;

/// The largest difference to a color that still counts as the same.
const SAME: f32 = 24.0;

/// How thick strokes are compared with the size of the letters, at most.
const THICKNESS: f64 = 0.16;

/// How wide the ring around the box is that shows what the letters stand on, in pixels, and how much of it a color may
/// fill that is not the paper.
const RING: usize = 3;
const PAPER: f64 = 0.5;

/// How far an outline or a shadow is from the letters at most, in pixels, and how much of their edges leads to it at
/// least.
const APART: usize = 4;
const OUTLINED: f64 = 0.35;

/// Finds the color of the letters, followed by that of an outline or a shadow if they have a strong one. There is no
/// color if nothing is more frequent in the box than around it.
pub(super) fn find(region: &Region) -> Option<Vec<Ink>> {
    let mut candidates: Vec<Candidate> =
        frequent(region).into_iter().map(|color| Candidate::new(region, color)).collect();
    candidates.sort_by(|a, b| b.score.total_cmp(&a.score));
    let first = candidates.first()?;
    let paper = median_around(region);
    let shift = |ink: &Ink| -> Ink { std::array::from_fn(|channel| ink[channel] - paper[channel]) };

    // An outline is as frequent as the letters, and has about their shape. The letters are inside of it.
    let (mut best, mut outline) = (first, None);
    for other in candidates.iter().skip(1).filter(|other| other.is_rival(first)) {
        if likeness(&shift(&first.ink), &shift(&other.ink)) > 0.9 {
            continue;
        }
        let (inside, outside) = (enclosed(region, &other.ink, &first.ink), enclosed(region, &first.ink, &other.ink));
        if inside.max(outside) > OUTLINED {
            let is_inside = inside > outside + 0.15;
            best = if is_inside { other } else { first };
            outline = Some(if is_inside { first.ink } else { other.ink });
            break;
        }
    }
    // Small letters are mostly mixtures of ink and paper. The ink is the color farthest away in the same direction.
    let mut ink = best.ink;
    for other in candidates.iter().filter(|other| other.is_rival(best)) {
        let (one, two) = (shift(&ink), shift(&other.ink));
        if length(&two) > length(&one) * 1.05 && likeness(&one, &two) > 0.95 {
            ink = other.ink;
        }
    }
    Some(std::iter::once(ink).chain(outline).collect())
}

/// How often a way out of one color in the box leads to another one within a few pixels.
fn enclosed(region: &Region, one: &Ink, other: &Ink) -> f64 {
    let (width, height) = (region.width as isize, region.height as isize);
    let has_color = |index: usize, ink: &Ink| difference(region.pixels[index], ink) <= SAME;
    let (mut all, mut hits) = (0_usize, 0_usize);
    for y in region.frame.top..region.frame.bottom {
        for x in (region.frame.left..region.frame.right).filter(|x| has_color(y * region.width + x, one)) {
            for (across, down) in [(-1, 0), (1, 0), (0, -1), (0, 1)] {
                for step in 1..=APART as isize {
                    let (x, y) = (x as isize + step * across, y as isize + step * down);
                    if !(0..width).contains(&x) || !(0..height).contains(&y) {
                        break;
                    }
                    let index = (y * width + x) as usize;
                    if has_color(index, one) {
                        break;
                    }
                    all += usize::from(step == 1);
                    if has_color(index, other) {
                        hits += 1;
                        break;
                    }
                }
            }
        }
    }
    hits as f64 / all.max(1) as f64
}

/// How much two shifts of color point in the same direction: 1 if they do.
fn likeness(one: &Ink, two: &Ink) -> f32 {
    let product: f32 = one.iter().zip(two).map(|(a, b)| a * b).sum();
    product / (length(one) * length(two)).max(1e-6)
}

/// The largest difference in any channel.
pub(super) fn difference(pixel: Pixel, ink: &Ink) -> f32 {
    ink.iter().zip(pixel).fold(0.0_f32, |most, (ink, channel)| most.max((ink - f32::from(channel)).abs()))
}

/// The median of a list of levels that is given by how often each of them occurs.
pub(super) fn median(counts: &[usize; 256]) -> usize {
    let half = counts.iter().sum::<usize>() / 2;
    let mut below = 0_usize;
    let is_middle = |count: &usize| {
        below += count;
        below > half
    };
    counts.iter().position(is_middle).unwrap_or(0)
}

fn length(shift: &Ink) -> f32 {
    shift.iter().map(|value| value * value).sum::<f32>().sqrt()
}

/// The median of each channel right around the box.
fn median_around(region: &Region) -> Ink {
    let mut counts = [[0; 256]; 3];
    for pixel in region.ring(paper_ring(region.size)) {
        for (counts, channel) in counts.iter_mut().zip(pixel) {
            counts[usize::from(*channel)] += 1;
        }
    }
    counts.map(|counts| median(&counts) as f32)
}

/// The middles of the cubes of colors that are more frequent in the box than around it, the clearest one first.
fn frequent(region: &Region) -> Vec<Ink> {
    let place = |[blue, green, red]: [usize; 3]| (blue * SIDE + green) * SIDE + red;
    let mut inside = vec![0_u32; SIDE * SIDE * SIDE];
    let mut outside = inside.clone();
    let mut count_outside = 0_u32;
    for (index, pixel) in region.pixels.iter().enumerate() {
        let place = place([pixel[0], pixel[1], pixel[2]].map(|channel| usize::from(channel) / STEP));
        if region.frame.contains(index % region.width, index / region.width) {
            inside[place] += 1;
        } else if !region.taken[index] {
            outside[place] += 1;
            count_outside += 1;
        }
    }
    let (all_inside, all_outside) = (region.frame.size() as f64, f64::from(count_outside.max(1)));

    // Each color together with the next one on every axis, so that it does not matter where the steps are.
    let cube = |corner: [usize; 3]| {
        (0..8).map(move |bits: usize| {
            place([corner[0] + (bits & 1), corner[1] + ((bits >> 1) & 1), corner[2] + (bits >> 2)])
        })
    };
    let mut is_taken = vec![false; inside.len()];
    let mut colors = Vec::new();
    for _ in 0..CANDIDATES {
        let mut best = (0.0, [0; 3]);
        for index in 0..STEPS * STEPS * STEPS {
            let corner = [index / STEPS / STEPS, index / STEPS % STEPS, index % STEPS];
            let (mut within, mut around) = (0, 0);
            for place in cube(corner) {
                within += inside[place];
                around += outside[place];
            }
            let score = f64::from(within) / all_inside - 1.5 * f64::from(around) / all_outside;
            if score > best.0 && !cube(corner).any(|place| is_taken[place]) {
                best = (score, corner);
            }
        }
        if best.0 <= 0.0 {
            break;
        }
        for place in cube(best.1) {
            is_taken[place] = true;
        }
        colors.push(best.1.map(|step| ((step + 1) * STEP) as f32));
    }
    colors
}

/// A color, and how much it looks like that of letters.
struct Candidate {
    ink: Ink,
    score: f64,
}

impl Candidate {
    /// Whether it is nearly as likely as the best one.
    fn is_rival(&self, best: &Self) -> bool {
        self.score > 0.0 && self.score * 5.0 >= best.score * 2.0
    }

    fn new(region: &Region, ink: Ink) -> Self {
        let ink = centered(region, ink);
        let (width, frame) = (region.width, region.frame);
        let is_ink: Vec<bool> = region.pixels.iter().map(|pixel| difference(*pixel, &ink) <= SAME).collect();

        // How much of the box and of its surroundings has the color, how long its edges are, and where along the line
        // it is.
        let slices = (frame.width() / region.size).max(1);
        let mut used = vec![0_usize; slices];
        let (mut inside, mut outside, mut all_outside, mut edges) = (0_usize, 0_usize, 0_usize, 0_usize);
        for (index, is_set) in is_ink.iter().enumerate() {
            let (x, y) = (index % width, index / width);
            if !frame.contains(x, y) {
                if !region.taken[index] {
                    all_outside += 1;
                    outside += usize::from(*is_set);
                }
                continue;
            }
            if *is_set {
                inside += 1;
                used[((x - frame.left) * slices / frame.width()).min(slices - 1)] += 1;
                edges += usize::from(x > 0 && !is_ink[index - 1]);
                edges += usize::from(x + 1 < width && !is_ink[index + 1]);
                edges += usize::from(y > 0 && !is_ink[index - width]);
                edges += usize::from(y + 1 < region.height && !is_ink[index + width]);
            }
        }
        let area = frame.size();
        let share = inside as f64 / area as f64 - 1.5 * outside as f64 / all_outside.max(1) as f64;
        let spread = used.iter().filter(|count| **count * slices * 50 >= area).count() as f64 / slices as f64;
        let thickness = 2.0 * inside as f64 / edges.max(1) as f64 / region.size as f64;
        let thinness = (THICKNESS / thickness.max(1e-6)).min(1.0);
        let mut score = share * (0.3 + 0.7 * spread) * thinness * thinness;
        // Letters are apart from each other. What goes on along the line, or right around it, is what they stand on.
        let widest = widest_area(region, &is_ink);
        if widest * 2 > region.size * 3 && widest * 2 > frame.width() {
            score *= (1.0 - widest as f64 / frame.width() as f64).max(0.05);
        }
        let (all, same) = region.ring(RING).fold((0_usize, 0_usize), |(all, same), pixel| {
            (all + 1, same + usize::from(difference(*pixel, &ink) <= SAME))
        });
        if score > 0.0 && same as f64 > PAPER * all as f64 {
            score = 0.0;
        }
        Self { ink, score }
    }
}

/// The width of the widest connected area in the box.
fn widest_area(region: &Region, is_ink: &[bool]) -> usize {
    let frame = region.frame;
    let is_part = |index: usize| {
        let (x, y) = (index % frame.width(), index / frame.width());
        is_ink[(y + frame.top) * region.width + x + frame.left]
    };
    let parts = Parts::new(frame.width(), frame.height(), is_part, |_| true).joined(false, &[], |_, _| true);
    let mut ends = vec![(usize::MAX, 0_usize); parts.runs.len()];
    for (index, run) in parts.runs.iter().enumerate() {
        let (left, right) = &mut ends[parts.first(index)];
        (*left, *right) = ((*left).min(run.start), (*right).max(run.end));
    }
    ends.iter().map(|(left, right)| right.saturating_sub(*left)).max().unwrap_or(0)
}

/// Moves a color into the middle of those in the box that are close to it.
fn centered(region: &Region, mut ink: Ink) -> Ink {
    for reach in [20.0, 20.0, 14.0, 14.0] {
        let (mut sum, mut count) = ([0.0_f64; 3], 0.0_f64);
        for y in region.frame.top..region.frame.bottom {
            for pixel in &region.pixels[y * region.width..][region.frame.left..region.frame.right] {
                if difference(*pixel, &ink) <= reach {
                    for (sum, channel) in sum.iter_mut().zip(pixel) {
                        *sum += f64::from(*channel);
                    }
                    count += 1.0;
                }
            }
        }
        if count > 0.0 {
            ink = sum.map(|sum| (sum / count) as f32);
        }
    }
    ink
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_median_is_in_the_middle() {
        let mut counts = [0; 256];
        assert_eq!(median(&counts), 0);
        counts[7] = 3;
        counts[200] = 4;
        assert_eq!(median(&counts), 200);
        counts[8] = 9;
        assert_eq!(median(&counts), 8);
    }
}
