//! Makes up what was behind the letters on a picture, from patches of what is around them (PatchMatch).
//!
//! Strokes are thin, so at a fraction of the size there are hardly any holes. The picture is filled there first and
//! then finer and finer. At each size every patch over a hole looks for the one that resembles it most, starting from
//! what its neighbors and the smaller picture have found, and the colors in the hole follow from all of the patches
//! over them.

use super::membrane::{self, Color, rounded};
use super::region::{Area, covered, flooded};
use super::seams;
use super::squares::{counts, details, sums};
use crate::parallel;
use crate::pixel::Pixel;

/// The side of a patch.
const SIDE: usize = 8;

/// How many sizes there are at most.
const SIZES: usize = 6;

/// How often patches and colors follow each other at every size, and how often the patches look around at the first one
/// that has holes, going by nothing but what is outside of them.
const ROUNDS: usize = 4;
const FIRST_LOOKS: usize = 3;

/// How far a patch looks at random at full size, in pixels, and how many patches it tries in the same row and column,
/// where stripes and tables go on.
const REACH: usize = 64;
const ALONG: usize = 3;

/// Rows a thread takes at a time. What a patch finds does not depend on the number of threads.
const BAND: usize = 16;

/// Pixels that are worth a thread.
const SHARE: usize = 1 << 13;

/// How far from a hole a pixel counts as being right next to it, and over how many pixels in each direction to compare
/// those. Patterns have to repeat within that distance.
const BESIDE: usize = 2;
const AROUND: usize = 16;

/// By how many levels these differ from their mean where a picture is calm, and where it is not calm at all.
const CALM: f32 = 1.5;
const RESTLESS: f32 = 4.0;

/// A patch that has found nothing yet.
const NOTHING: u32 = u32::MAX;

/// Fills the holes. Without a single patch around them, the colors at their edges are spread instead.
pub(super) fn fill(pixels: &mut [Pixel], holes: &[bool], width: usize, workers: usize) {
    let colors = pixels.iter().map(|pixel| membrane::color(*pixel)).collect();
    let mut pictures = vec![Picture { colors, holes: holes.to_vec(), width }];
    while let Some(last) = pictures.last()
        && last.holes.contains(&true)
        && last.width.min(last.height()) >= 2 * SIDE + 2
        && pictures.len() < SIZES
    {
        let (colors, holes, width) = membrane::halved(&last.colors, &last.holes, last.width);
        pictures.push(Picture { colors, holes, width });
    }

    let mut smaller: Option<(Picture, Option<Matches>)> = None;
    while let Some(mut picture) = pictures.pop() {
        match &smaller {
            Some((small, _)) => {
                let Picture { colors, holes, width } = &mut picture;
                membrane::enlarge(&small.colors, small.width, colors, holes, *width);
            }
            None => membrane::close(&mut picture.colors, &picture.holes, picture.width),
        }
        let scale = pictures.len();
        let matches = if picture.holes.contains(&true) {
            let hint =
                smaller.as_ref().and_then(|(small, matches)| matches.as_ref().map(|matches| (small.width, matches)));
            let synthesis = Synthesis { scale, workers: workers.min(picture.colors.len() / SHARE + 1) };
            synthesis.run(&mut picture, hint)
        } else {
            None
        };
        smaller = Some((picture, matches));
    }
    let Some((mut picture, _)) = smaller else { return };
    calm_down(&mut picture.colors, pixels, holes, width);
    for ((pixel, color), _) in pixels.iter_mut().zip(&picture.colors).zip(holes).filter(|(_, is_hole)| **is_hole) {
        *pixel = rounded(color);
    }
}

/// Where the pixels right next to a hole are calm, the colors in it follow from them alone. Patches from elsewhere
/// could only do harm there, most of all on a small plate, which looks like nothing else in the picture.
fn calm_down(colors: &mut [Color], pixels: &[Pixel], holes: &[bool], width: usize) {
    let mut beside = flooded(holes.to_vec(), width, BESIDE, |_| true);
    beside.iter_mut().zip(holes).for_each(|(is_beside, is_hole)| *is_beside &= !is_hole);
    let brightness: Vec<f32> = pixels.iter().map(membrane::brightness).collect();
    let steps: Vec<f32> = details(&brightness, &beside, width, AROUND).into_iter().map(f32::abs).collect();
    let (steps, counts) = (sums(&steps, width, AROUND), counts(&beside, width, AROUND));
    let share = |index: usize| {
        let unrest = if counts[index] > 0.0 { steps[index] / counts[index] } else { f32::INFINITY };
        ((unrest - CALM) / (RESTLESS - CALM)).clamp(0.0, 1.0)
    };
    if !(0..holes.len()).any(|index| holes[index] && share(index) < 1.0) {
        return;
    }
    let mut paper: Vec<Color> = pixels.iter().map(|pixel| membrane::color(*pixel)).collect();
    membrane::close(&mut paper, holes, width);
    for (index, color) in colors.iter_mut().enumerate().filter(|(index, _)| holes[*index]) {
        *color = membrane::mixed(&paper[index], color, share(index));
    }
}

/// The picture at one of the sizes.
struct Picture {
    colors: Vec<Color>,
    holes: Vec<bool>,
    width: usize,
}

impl Picture {
    fn height(&self) -> usize {
        self.colors.len() / self.width
    }
}

/// For the upper left corner of each patch the corner of the patch that resembles it most, and how different they are.
struct Matches {
    sources: Vec<u32>,
    costs: Vec<u32>,
}

/// How to fill a picture at one size.
struct Synthesis {
    /// How many times the size is still going to double.
    scale: usize,
    workers: usize,
}

impl Synthesis {
    /// Fills the holes of the picture. `hint` is what was found at half the size, with the width there.
    fn run(&self, picture: &mut Picture, hint: Option<(usize, &Matches)>) -> Option<Matches> {
        let (width, height) = (picture.width, picture.height());
        let mut pixels: Vec<Pixel> = picture.colors.iter().map(rounded).collect();
        let (is_source, is_target) = corners(&picture.holes, width);
        if !is_source.contains(&true) {
            membrane::even_out(&mut picture.colors, &picture.holes, width, 4 * ROUNDS);
            return None;
        }
        let mut matches = Matches { sources: vec![NOTHING; pixels.len()], costs: vec![u32::MAX; pixels.len()] };
        if let Some((small_width, small)) = hint {
            matches.follow(small, small_width, width, &is_source, &is_target);
        }

        // What is known counts for more than what is made up, and is all that counts as long as there is nothing else.
        let weights = |made_up: u8, known: u8| -> Vec<[u8; 4]> {
            let weight = |is_hole: &bool| if *is_hole { made_up } else { known };
            picture.holes.iter().map(|is_hole| [weight(is_hole), weight(is_hole), weight(is_hole), 0]).collect()
        };
        let mut looks = 0;
        let mut look = |matches: &mut Matches, pixels: &[Pixel], weights: &[[u8; 4]], is_fresh: bool| {
            let search = Search {
                pixels,
                weights,
                is_source: &is_source,
                is_target: &is_target,
                width,
                height,
                reach: (REACH >> self.scale).max(SIDE),
                is_fresh,
                is_backward: looks % 2 == 1,
                seed: (self.scale * 100 + looks) as u32,
            };
            search.run(matches, self.workers);
            looks += 1;
        };
        if hint.is_none() {
            let weights = weights(0, 1);
            for round in 0..FIRST_LOOKS {
                look(&mut matches, &pixels, &weights, round == 0);
            }
            pixels = mixed(&pixels, &picture.holes, width, &matches, self.workers);
        }
        let weights = weights(1, 2);
        for round in 1..=ROUNDS {
            look(&mut matches, &pixels, &weights, true);
            if round < ROUNDS || self.scale > 0 {
                pixels = mixed(&pixels, &picture.holes, width, &matches, self.workers);
            }
        }
        if self.scale == 0 {
            // At full size nothing is mixed, which would be soft: every pixel is a copy.
            let origins = origins(&picture.holes, width, &matches);
            seams::copy(&mut pixels, &picture.holes, &origins, width);
        }
        picture.colors = pixels.into_iter().map(membrane::color).collect();
        Some(matches)
    }
}

/// The upper left corners of the patches without a hole, and of those with one.
fn corners(holes: &[bool], width: usize) -> (Vec<bool>, Vec<bool>) {
    let height = holes.len() / width;
    // A corner reaches every pixel of its patch.
    let reached = (0..holes.len()).filter(|&index| holes[index]).map(|index| {
        let (x, y) = (index % width, index / width);
        Area { top: y.saturating_sub(SIDE - 1), left: x.saturating_sub(SIDE - 1), bottom: y + 1, right: x + 1 }
    });
    let has_hole = covered(reached, width, height);
    let is_corner = |index: usize| index % width + SIDE <= width && index / width + SIDE <= height;
    let sources = has_hole.iter().enumerate().map(|(index, has_hole)| !has_hole && is_corner(index)).collect();
    let targets = has_hole.iter().enumerate().map(|(index, has_hole)| *has_hole && is_corner(index)).collect();
    (sources, targets)
}

impl Matches {
    /// Starts from what patches at half the size have found.
    fn follow(&mut self, small: &Self, small_width: usize, width: usize, is_source: &[bool], is_target: &[bool]) {
        let small_height = small.sources.len() / small_width;
        for index in (0..self.sources.len()).filter(|&index| is_target[index]) {
            let (x, y) = (index % width, index / width);
            let place = (y / 2).min(small_height - 1) * small_width + (x / 2).min(small_width - 1);
            let source = small.sources[place];
            if source == NOTHING {
                continue;
            }
            let source = source as usize;
            let (x, y) = (source % small_width * 2 + x % 2, source / small_width * 2 + y % 2);
            let source = y * width + x;
            if x < width && source < is_source.len() && is_source[source] {
                self.sources[index] = source as u32;
            }
        }
    }
}

/// One look around for better patches.
struct Search<'a> {
    pixels: &'a [Pixel],
    /// How much each channel of a pixel counts in the patch that looks for another one.
    weights: &'a [[u8; 4]],
    is_source: &'a [bool],
    is_target: &'a [bool],
    width: usize,
    height: usize,
    reach: usize,
    /// Whether the pixels have changed since the last look.
    is_fresh: bool,
    /// From the lower right corner to the upper left one.
    is_backward: bool,
    seed: u32,
}

/// The best patch so far.
#[derive(Clone, Copy)]
struct Match {
    source: u32,
    cost: u32,
}

impl Search<'_> {
    fn run(&self, matches: &mut Matches, workers: usize) {
        let before = matches.sources.clone();
        let before = before.as_slice();
        let size = self.width * BAND;
        let bands = matches.sources.chunks_mut(size).zip(matches.costs.chunks_mut(size)).enumerate();
        parallel::for_each(workers, bands, || {
            move |(band, (sources, costs)): (usize, (&mut [u32], &mut [u32]))| {
                self.look(band * BAND, sources, costs, before);
            }
        });
    }

    /// Handles some rows from `top` on. Those of other bands are only known as they were `before`.
    fn look(&self, top: usize, sources: &mut [u32], costs: &mut [u32], before: &[u32]) {
        let (width, rows) = (self.width, sources.len() / self.width);
        for step in 0..rows {
            let row = if self.is_backward { rows - 1 - step } else { step };
            let y = top + row;
            let mut random = Random::new(self.seed, y as u32);
            for step in 0..width {
                let x = if self.is_backward { width - 1 - step } else { step };
                let index = y * width + x;
                if !self.is_target[index] {
                    continue;
                }
                let place = row * width + x;
                let mut best = Match { source: sources[place], cost: costs[place] };
                if self.is_fresh && best.source != NOTHING {
                    best.cost = self.cost(index, best.source as usize, u32::MAX);
                }
                // What the neighbors that were handled just before have found, moved along with this patch.
                let (beside, above) = if self.is_backward {
                    let below = if row + 1 < rows { sources.get(place + width) } else { before.get(index + width) };
                    ((x + 1 < width).then(|| sources[place + 1]), below.copied())
                } else {
                    let above = if row > 0 {
                        Some(sources[place - width])
                    } else {
                        index.checked_sub(width).map(|index| before[index])
                    };
                    ((x > 0).then(|| sources[place - 1]), above)
                };
                for (neighbor, distance) in [(beside, 1), (above, width)] {
                    let Some(source) = neighbor.filter(|source| *source != NOTHING) else { continue };
                    let source = source as usize;
                    let moved = if self.is_backward { source.checked_sub(distance) } else { Some(source + distance) };
                    if let Some(moved) = moved.filter(|moved| *moved < self.is_source.len()) {
                        self.consider(index, moved, &mut best);
                    }
                }
                if self.is_fresh {
                    for _ in 0..ALONG {
                        let row = random.below(self.height);
                        self.consider(index, row * width + x, &mut best);
                        if let Some(column) = random.near(x, self.reach, width) {
                            self.consider(index, y * width + column, &mut best);
                        }
                    }
                }
                let mut reach = self.reach;
                while reach > 0 {
                    // Without anything to start from it takes more luck.
                    let tries = if best.source == NOTHING { 8 } else { 1 };
                    for _ in 0..tries {
                        let source = best.source as usize;
                        let (x, y) = if best.source == NOTHING { (x, y) } else { (source % width, source / width) };
                        let column = random.near(x, reach, width);
                        let row = random.near(y, reach.min(self.height), self.height);
                        if let (Some(column), Some(row)) = (column, row) {
                            self.consider(index, row * width + column, &mut best);
                        }
                    }
                    reach /= 2;
                }
                (sources[place], costs[place]) = (best.source, best.cost);
            }
        }
    }

    /// Takes another patch if it resembles the one at `target` more.
    fn consider(&self, target: usize, source: usize, best: &mut Match) {
        if self.is_source[source] && source as u32 != best.source {
            let cost = self.cost(target, source, best.cost);
            if cost < best.cost {
                *best = Match { source: source as u32, cost };
            }
        }
    }

    /// The weighted sum of the squares of all differences between two patches. Gives up at `limit`.
    fn cost(&self, target: usize, source: usize, limit: u32) -> u32 {
        let mut cost = 0_u32;
        for row in (0..SIDE).map(|row| row * self.width) {
            let wanted = self.pixels[target + row..][..SIDE].as_flattened();
            let found = self.pixels[source + row..][..SIDE].as_flattened();
            let weights = self.weights[target + row..][..SIDE].as_flattened();
            for ((wanted, found), weight) in wanted.iter().zip(found).zip(weights) {
                let difference = i32::from((i16::from(*wanted) - i16::from(*found)) * i16::from(*weight));
                cost += (difference * difference) as u32;
            }
            if cost >= limit {
                break;
            }
        }
        cost
    }
}

/// Numbers without a pattern, the same ones every time (xorshift).
struct Random(u32);

impl Random {
    fn new(seed: u32, row: u32) -> Self {
        let mut random = Self((seed.wrapping_mul(0x9E37_79B1) ^ row.wrapping_mul(0x85EB_CA77)) | 1);
        // The first numbers of similar seeds are similar.
        for _ in 0..4 {
            random.below(2);
        }
        random
    }

    fn below(&mut self, limit: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 as usize % limit
    }

    /// A place at most `reach` away from another one, if it is one below the limit.
    fn near(&mut self, place: usize, reach: usize, limit: usize) -> Option<usize> {
        (place + self.below(2 * reach + 1)).checked_sub(reach).filter(|&place| place < limit)
    }
}

/// The patches over a pixel, and what each of them says it should be: the corner of the patch, and the pixel to copy.
fn proposals(index: usize, width: usize, matches: &Matches) -> impl Iterator<Item = (usize, usize)> {
    let (x, y) = (index % width, index / width);
    let sources = matches.sources.as_slice();
    let steps =
        (0..SIDE.min(y + 1)).flat_map(move |down| (0..SIDE.min(x + 1)).map(move |across| down * width + across));
    let patches = steps.map(move |step| (index - step, step)).filter(move |(patch, _)| sources[*patch] != NOTHING);
    patches.map(move |(patch, step)| (patch, sources[patch] as usize + step))
}

/// Gives every pixel in a hole the mean of what the patches over it say. The better they fit, the more they count.
fn mixed(pixels: &[Pixel], holes: &[bool], width: usize, matches: &Matches, workers: usize) -> Vec<Pixel> {
    let mut result = pixels.to_vec();
    parallel::for_each(workers, result.chunks_mut(width * BAND).enumerate(), || {
        move |(band, rows): (usize, &mut [Pixel])| {
            for (index, pixel) in (band * BAND * width..).zip(rows).filter(|(index, _)| holes[*index]) {
                let costs = proposals(index, width, matches).map(|(patch, _)| matches.costs[patch]);
                let Some(least) = costs.min() else { continue };
                let scale = 1.0 / (least as f32 + 400.0);
                let (mut sum, mut total) = ([0.0_f32; 4], 0.0_f32);
                for (patch, source) in proposals(index, width, matches) {
                    let excess = 1.0 + (matches.costs[patch] - least) as f32 * scale;
                    let weight = 1.0 / (excess * excess);
                    for (sum, channel) in sum.iter_mut().zip(pixels[source]) {
                        *sum += weight * f32::from(channel);
                    }
                    total += weight;
                }
                *pixel = sum.map(|sum| (sum / total + 0.5) as u8);
            }
        }
    });
    result
}

/// For every pixel in a hole the one that the best patch over it wants to copy.
fn origins(holes: &[bool], width: usize, matches: &Matches) -> Vec<Option<u32>> {
    let origin = |index: usize| {
        let best = proposals(index, width, matches).min_by_key(|(patch, _)| matches.costs[*patch]);
        best.map(|(_, source)| source as u32)
    };
    holes.iter().enumerate().map(|(index, is_hole)| if *is_hole { origin(index) } else { None }).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: usize = 90;
    const HEIGHT: usize = 60;

    /// Fills vertical strokes, 4 pixels wide, in the middle of a picture.
    fn filled(color: impl Fn(usize, usize) -> Pixel, workers: usize) -> Vec<Pixel> {
        let is_hole = |x: usize, y: usize| (20..70).contains(&x) && (20..40).contains(&y) && x % 10 < 4;
        let places = || (0..WIDTH * HEIGHT).map(|index| (index % WIDTH, index / WIDTH));
        let holes: Vec<bool> = places().map(|(x, y)| is_hole(x, y)).collect();
        let mut pixels: Vec<Pixel> =
            places().map(|(x, y)| if is_hole(x, y) { [255, 0, 255, 255] } else { color(x, y) }).collect();
        fill(&mut pixels, &holes, WIDTH, workers);
        for ((x, y), pixel) in places().zip(&pixels) {
            assert!(is_hole(x, y) || *pixel == color(x, y), "{x}, {y} is outside of the holes");
        }
        pixels
    }

    #[test]
    fn patterns_go_on() {
        let stripes = |_: usize, y: usize| if y % 12 < 6 { [200, 210, 220, 255] } else { [120, 100, 90, 255] };
        let slanted = |x: usize, y: usize| if (x + y) % 14 < 7 { [90, 90, 90, 255] } else { [160, 170, 180, 255] };
        let patterns: [&dyn Fn(usize, usize) -> Pixel; 2] = [&stripes, &slanted];
        for (number, pattern) in patterns.into_iter().enumerate() {
            let pixels = filled(pattern, 1);
            let is_wrong = |(index, found): &(usize, &Pixel)| {
                crate::pixel::difference(**found, pattern(index % WIDTH, index / WIDTH)) > 4
            };
            // Out of 400 in the holes.
            let wrong = pixels.iter().enumerate().filter(is_wrong).count();
            assert!(wrong <= 16, "{wrong} pixels of pattern {number}");
        }
    }

    #[test]
    fn the_number_of_threads_does_not_matter() {
        let texture = |x: usize, y: usize| {
            let level = ((x * 7919 + y * 104_729 + x * y * 31) % 97) as u8;
            [level, 90 + level / 2, 200 - level, 255]
        };
        assert!(filled(texture, 1) == filled(texture, 5));
    }

    #[test]
    fn a_small_plate_keeps_its_color() {
        const PLATE: Pixel = [60, 20, 210, 255];
        let is_plate = |x: usize, y: usize| (15..75).contains(&x) && (18..42).contains(&y);
        let is_hole = |x: usize, y: usize| (24..66).contains(&x) && (25..35).contains(&y) && x % 9 < 3;
        let mut random = 5_u32;
        let mut pixels = Vec::new();
        for index in 0..WIDTH * HEIGHT {
            random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let level = (random >> 24) as u8;
            pixels.push(if is_plate(index % WIDTH, index / WIDTH) { PLATE } else { [level, 255 - level, 90, 255] });
        }
        let holes: Vec<bool> = (0..pixels.len()).map(|index| is_hole(index % WIDTH, index / WIDTH)).collect();
        for (pixel, _) in pixels.iter_mut().zip(&holes).filter(|(_, is_hole)| **is_hole) {
            *pixel = [255; 4];
        }
        fill(&mut pixels, &holes, WIDTH, 1);
        let is_same = |(pixel, is_hole): (&Pixel, &bool)| !is_hole || crate::pixel::difference(*pixel, PLATE) <= 2;
        assert!(pixels.iter().zip(&holes).all(is_same));
    }

    #[test]
    fn fills_pictures_of_any_size() {
        for (width, height) in [(1, 1), (3, 40), (8, 8), (9, 20), (40, 7)] {
            for is_full in [true, false] {
                let mut pixels = vec![[80, 90, 100, 255]; width * height];
                let holes: Vec<bool> = (0..pixels.len()).map(|index| is_full || index % 5 == 2).collect();
                fill(&mut pixels, &holes, width, 2);
                if !is_full {
                    assert!(pixels.iter().all(|pixel| *pixel == [80, 90, 100, 255]), "{width} × {height}");
                }
            }
        }
    }

    #[test]
    fn finds_corners_of_patches() {
        let mut holes = [false; 20 * 10];
        holes[5 * 20 + 12] = true;
        let (sources, targets) = corners(&holes, 20);
        let place = |index: usize| (index % 20, index / 20);
        for index in 0..holes.len() {
            let (x, y) = place(index);
            let fits = x <= 12 && y <= 2;
            let has_hole = (5..=12).contains(&x);
            assert_eq!((sources[index], targets[index]), (fits && !has_hole, fits && has_hole), "{x}, {y}");
        }
    }
}
