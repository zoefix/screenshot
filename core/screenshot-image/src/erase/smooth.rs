//! Text on colors that change evenly: gradients, blurred pictures, and plain colors with a little noise in them.
//!
//! The paper is made of quadratic surfaces, each of them fitted to the calm pixels around a place and blended with the
//! next ones. What does not follow a surface, such as the letters, loses its influence from round to round.

use std::ops::Range;

use super::halo::{self, Halo};
use super::marks::{Kind, Mark, Marks, Role, Tolerance};
use super::membrane::{self, Color, distance, rounded};
use super::region::{Area, Region, flooded};
use super::squares::{counts, details, median};
use super::{Erased, Finding, Reading, grain};
use crate::pixel::{self, Pixel};

/// The largest step between neighbors on an even paper.
const STEEP: u8 = 3;

/// The greatest mean difference to the pixels that are known to be paper.
const NOISE: f32 = 3.0;

/// The largest difference between the pixels of a line that separates.
const ALIKE: u8 = 6;

/// How much of the paper stands out from its neighbors by a level or two if the original is dithered or has grain.
const GRAIN: f64 = 0.015;

/// The size of the most common dither patterns.
const PATTERN: isize = 8;

/// The fewest pixels a paper is made up from, and the least part of the pixels around one of them that has to be known.
const LEAST: usize = 40;
const COMPANY: f32 = 0.1;

/// How much of what is in the box may belong to something other than the letters.
const LOST: f64 = 0.05;

/// 1, u, v, u², uv and v² at a place u, v.
const TERMS: usize = 6;

/// How often a surface is fitted, and the difference in levels at which a pixel has lost most of its influence in the
/// first of these rounds. It gets smaller by half each time.
const ROUNDS: usize = 7;
const DOUBT: f64 = 48.0;

pub(super) fn read(region: &Region) -> Finding {
    let calm = calm(region);
    // Right around the box, or farther away if there is light around the letters.
    let tight = region.frame.grown((region.size / 4).max(6), region.width, region.height);
    let wide = region.frame.grown(halo::reach(region.scale), region.width, region.height);
    for (area, inner) in [(tight, region.frame), (region.whole(), wide)] {
        if let Some(draft) = Draft::new(region, &calm, area, &inner) {
            match study(region, &calm, draft) {
                Finding::Unfit => {}
                finding => return finding,
            }
        }
    }
    Finding::Unfit
}

/// Looks for the letters on a paper that seems to fit.
fn study(region: &Region, calm: &[bool], draft: Draft) -> Finding {
    let width = region.width;
    let contrast = draft.contrast(region);
    let expected: Vec<Pixel> = draft.paper.iter().map(rounded).collect();
    let marks = Marks::read(region, &expected, &contrast, &Tolerance { line: ALIKE, neighbors_touch: false });
    if !marks.has_letters() {
        return if marks.are_few(region) { Finding::Nothing } else { Finding::Unfit };
    }
    // Letters end before the paper does. What goes on is another surface behind them.
    let is_surface = |mark: &Mark| mark.role == Role::Letter && region.is_cut(&mark.area, &draft.area);
    let lost = marks.share(|role| !matches!(role, Role::Letter | Role::Icon));
    if lost > LOST || marks.list.iter().any(is_surface) {
        return Finding::Unfit;
    }

    let is_free = |kind: &Kind| matches!(kind, Kind::Paper | Kind::Letter);
    let mut free: Vec<bool> = marks.kinds.iter().map(is_free).collect();
    marks.add_traces(region, &mut free);
    let edge = if region.scale < 1.5 { 1 } else { 2 };
    let strokes = marks.strokes(&contrast, width);
    let letters = flooded(strokes, width, edge + 1, |index| marks.kinds[index] == Kind::Letter);
    let mut hole = flooded(letters, width, edge, |index| free[index]);

    // The paper without any light the letters throw on it, if they do.
    let reach = halo::reach(region.scale);
    let halo = Halo::new(&hole, width, reach);
    let clean = |is_lit: &dyn Fn(usize) -> bool, more: usize| {
        draft.without(region, &|index: usize| free[index] && calm[index] && !is_lit(index), more)
    };
    let unlit = clean(&|index: usize| !halo.is_outside(index), reach);
    let extent = unlit.map_or([0, 0], |(paper, _)| halo.extent(&region.pixels, &paper, draft.noise));
    let is_lit = |index: usize| halo.covers(index, extent);
    let better = if extent == [0, 0] { None } else { clean(&is_lit, extent[0].max(extent[1])) };
    if better.is_some() {
        hole = (0..hole.len()).map(|index| is_lit(index) && free[index]).collect();
    }
    let (paper, known) = better.unwrap_or((draft.paper, draft.known));
    let mut filling = fill(region, &paper, &hole, &known);
    marks.continue_lines(region, &hole, &mut filling);
    Finding::Text(Box::new(Reading { kind: Erased::Gradient, paper: expected, marks, hole, filling }))
}

/// Pixels that hardly differ from those around them, so they are no edge of anything.
fn calm(region: &Region) -> Vec<bool> {
    let (width, pixels) = (region.width, region.pixels.as_slice());
    let mut calm = vec![true; pixels.len()];
    for index in 0..pixels.len() {
        let before = [(!index.is_multiple_of(width)).then(|| index - 1), index.checked_sub(width)];
        for neighbor in before.into_iter().flatten() {
            if pixel::difference(pixels[index], pixels[neighbor]) > STEEP {
                calm[index] = false;
                calm[neighbor] = false;
            }
        }
    }
    calm
}

/// A first idea of the paper.
struct Draft {
    /// Where it was looked for.
    area: Area,
    paper: Vec<Color>,
    /// Pixels that are paper for certain, and those that may be.
    known: Vec<bool>,
    likely: Vec<bool>,
    /// The greatest difference between the first ones and the surfaces the paper is made of, and how far they are from
    /// the paper on average.
    limit: f32,
    noise: f32,
}

impl Draft {
    /// Fits the paper in an area. None unless it explains most of what lies outside of `inner` and something in the
    /// box, and explains it well.
    fn new(region: &Region, calm: &[bool], area: Area, inner: &Area) -> Option<Self> {
        let (width, frame) = (region.width, region.frame);
        let mut good = vec![false; calm.len()];
        for y in area.top..area.bottom {
            let row = y * width + area.left..y * width + area.right;
            good[row.clone()].copy_from_slice(&calm[row]);
        }
        let surfaces = Surfaces::fit(region, &area, &good, 0)?.colors(width, region.height);
        let errors: Vec<f32> = (0..good.len()).map(|index| distance(&region.color(index), &surfaces[index])).collect();

        // Next to letters with little contrast the paper has to be known better.
        let mut levels = [0_usize; 256];
        for y in frame.top..frame.bottom {
            for error in &errors[y * width + frame.left..y * width + frame.right] {
                levels[usize::from(*error as u8)] += 1;
            }
        }
        let mut rest = frame.size() * 97 / 100;
        let contrast = levels.iter().position(|count| {
            let is_reached = *count > rest;
            rest = rest.saturating_sub(*count);
            is_reached
        });
        let limit = (0.3 * contrast.unwrap_or(0) as f32).clamp(4.0, 16.0);

        let known: Vec<bool> = good.iter().zip(&errors).map(|(is_good, error)| *is_good && *error <= limit).collect();
        let (mut inside, mut outside, mut explained) = (0, 0, 0);
        for y in area.top..area.bottom {
            for x in area.left..area.right {
                let is_known = usize::from(known[y * width + x]);
                if frame.contains(x, y) {
                    inside += is_known;
                } else if !inner.contains(x, y) {
                    outside += 1;
                    explained += is_known;
                }
            }
        }
        if outside == 0 || explained * 10 < outside * 6 || inside * 50 < frame.size() {
            return None;
        }
        let likely = errors.iter().map(|error| *error <= 2.0 * limit).collect();
        let known = without_strangers(region, &surfaces, known);
        let (paper, noise) = settled(region, surfaces, &known);
        (noise <= NOISE).then_some(Self { area, paper, known, likely, limit, noise })
    }

    /// How much everything that is no paper stands out from it.
    fn contrast(&self, region: &Region) -> Vec<u8> {
        let least = (4.0 * self.noise).max(2.0);
        let mut contrast = vec![0; self.known.len()];
        for y in self.area.top..self.area.bottom {
            let row = y * region.width + self.area.left..y * region.width + self.area.right;
            for (index, contrast) in row.clone().zip(&mut contrast[row]) {
                let difference = distance(&region.color(index), &self.paper[index]);
                if !self.known[index] && difference > least {
                    *contrast = difference as u8;
                }
            }
        }
        contrast
    }

    /// The paper that follows from good pixels alone, and those of them it is certain about. The surfaces look `more`
    /// pixels further than usual.
    fn without(
        &self,
        region: &Region,
        is_good: &dyn Fn(usize) -> bool,
        more: usize,
    ) -> Option<(Vec<Color>, Vec<bool>)> {
        let mut good: Vec<bool> = (0..self.likely.len()).map(|index| self.likely[index] && is_good(index)).collect();
        let is_enough = |good: &[bool]| good.iter().filter(|is_good| **is_good).count() >= LEAST;
        if !is_enough(&good) {
            return None;
        }
        let surfaces = Surfaces::fit(region, &region.whole(), &good, more)?.colors(region.width, region.height);
        for (index, good) in good.iter_mut().enumerate() {
            *good &= distance(&region.color(index), &surfaces[index]) <= self.limit;
        }
        let known = without_strangers(region, &surfaces, good);
        is_enough(&known).then(|| (settled(region, surfaces, &known).0, known))
    }
}

/// Leaves out known pixels that differ from the ones around them, or are all on their own: faint light and shadow
/// between the letters may well look like paper.
fn without_strangers(region: &Region, surfaces: &[Color], mut known: Vec<bool>) -> Vec<bool> {
    let rest = |(index, surface): (usize, &Color)| {
        let color = region.color(index);
        (0..3).map(|channel| color[channel] - surface[channel]).sum::<f32>() / 3.0
    };
    let rests: Vec<f32> = surfaces.iter().enumerate().map(rest).collect();
    let radius = (region.size / 4).max(6);
    let (details, counts) = (details(&rests, &known, region.width, radius), counts(&known, region.width, radius));
    let mut sizes: Vec<f32> =
        details.iter().zip(&known).filter(|(_, is_known)| **is_known).map(|(detail, _)| detail.abs()).collect();
    let most = (4.0 * 1.48 * median(&mut sizes)).max(2.0);
    let least = COMPANY * ((2 * radius + 1) * (2 * radius + 1)) as f32;
    for ((is_known, detail), count) in known.iter_mut().zip(details).zip(counts) {
        *is_known &= detail.abs() <= most && count >= least;
    }
    known
}

/// Makes a paper of nothing but surfaces follow the pixels that are known more closely. Also returns how far these
/// still are from it on average.
fn settled(region: &Region, mut paper: Vec<Color>, known: &[bool]) -> (Vec<Color>, f32) {
    let (width, height) = (region.width, region.height);
    let mut rests = vec![[0.0; 4]; paper.len()];
    for (index, rest) in rests.iter_mut().enumerate().filter(|(index, _)| known[*index]) {
        let (x, y) = (index % width, index / width);
        let columns = x.saturating_sub(1)..width.min(x + 2);
        let rows = y.saturating_sub(1)..height.min(y + 2);
        let close = rows.flat_map(|y| columns.clone().map(move |x| y * width + x)).filter(|&index| known[index]);
        *rest = membrane::mean(close.map(|index| {
            let (color, surface) = (region.color(index), paper[index]);
            std::array::from_fn(|channel| color[channel] - surface[channel])
        }))
        .unwrap_or_default();
    }
    let unknown: Vec<bool> = known.iter().map(|is_known| !is_known).collect();
    membrane::close(&mut rests, &unknown, width);
    let (mut squares, mut count) = (0.0_f64, 0.0_f64);
    for (index, (color, rest)) in paper.iter_mut().zip(rests).enumerate() {
        for (channel, rest) in color.iter_mut().zip(rest) {
            *channel += rest;
        }
        if known[index] {
            squares += f64::from(distance(&region.color(index), color)).powi(2);
            count += 1.0;
        }
    }
    (paper, (squares / count.max(1.0)).sqrt() as f32)
}

/// The paper as pixels, in the hole with the same grain or dithering as around it.
fn fill(region: &Region, paper: &[Color], hole: &[bool], known: &[bool]) -> Vec<Pixel> {
    let (width, height) = (region.width as isize, region.height as isize);
    let mut filling: Vec<Pixel> = paper.iter().map(rounded).collect();
    if grain(&region.pixels, &filling, region.width) < GRAIN {
        return filling;
    }
    // Whole patterns away, so that a pattern goes on in the hole.
    let mut steps: Vec<(isize, isize)> = Vec::new();
    for distance in (1..=8).map(|count| count * PATTERN) {
        steps.extend([(0, distance), (0, -distance), (distance, 0), (-distance, 0)]);
        if distance > PATTERN {
            steps.extend([(distance, PATTERN), (-distance, PATTERN), (distance, -PATTERN), (-distance, -PATTERN)]);
        }
    }
    for index in (0..hole.len()).filter(|&index| hole[index]) {
        let (x, y) = (index as isize % width, index as isize / width);
        let source = steps.iter().find_map(|(across, down)| {
            let (x, y) = (x + across, y + down);
            let is_inside = (0..width).contains(&x) && (0..height).contains(&y);
            is_inside.then_some((y * width + x) as usize).filter(|&source| known[source] && !hole[source])
        });
        if let Some(source) = source {
            let (color, plain) = (region.color(source), paper[source]);
            filling[index] =
                rounded(&std::array::from_fn(|channel| paper[index][channel] + color[channel] - plain[channel]));
        }
    }
    filling
}

/// The factors of the terms for each channel.
type Surface = [[f64; 4]; TERMS];

/// Surfaces around places in a grid.
struct Surfaces {
    columns: Vec<f64>,
    rows: Vec<f64>,
    /// How far each of them was fitted. u and v are parts of this.
    reach: f64,
    list: Vec<Surface>,
}

impl Surfaces {
    /// Fits surfaces to the good pixels of an area, about as far apart as the letters are high. They look `more` pixels
    /// further than usual. None where there is too little to go by.
    fn fit(region: &Region, area: &Area, good: &[bool], more: usize) -> Option<Self> {
        let size = region.size;
        let spacing = size.max(16) as f64;
        let columns = places(area.left, area.right, spacing);
        let rows = places(area.top, area.bottom, spacing * 1.5);
        let least = if rows.len() == 1 { area.height() as f64 * 0.525 } else { 0.0 };
        let reach = (spacing * 1.25).max(least) + more as f64;
        let step = 1 + usize::from(size >= 24) + 2 * usize::from(size >= 64);
        let sample = Sample { region, area, good, reach, step };
        let mut list = Vec::with_capacity(columns.len() * rows.len());
        for row in &rows {
            for column in &columns {
                list.push(sample.surface(*column, *row)?);
            }
        }
        Some(Self { columns, rows, reach, list })
    }

    /// The colors of all pixels.
    fn colors(&self, width: usize, height: usize) -> Vec<Color> {
        let mut colors = Vec::with_capacity(width * height);
        // What is left of the surfaces above each other in a row of pixels: factors for 1, u and u².
        let mut curves = vec![[[0.0_f64; 4]; 3]; self.columns.len()];
        for y in 0..height {
            let (first, share) = between(&self.rows, y);
            for (column, curve) in curves.iter_mut().enumerate() {
                *curve = [[0.0; 4]; 3];
                for (row, weight) in
                    [(first, 1.0 - share), (first + 1, share)].into_iter().filter(|(_, part)| *part > 0.0)
                {
                    let [one, u, v, uu, uv, vv] = &self.list[row * self.columns.len() + column];
                    let place = (y as f64 - self.rows[row]) / self.reach;
                    for channel in 0..4 {
                        curve[0][channel] += weight * (one[channel] + place * (v[channel] + place * vv[channel]));
                        curve[1][channel] += weight * (u[channel] + place * uv[channel]);
                        curve[2][channel] += weight * uu[channel];
                    }
                }
            }
            for x in 0..width {
                let (first, share) = between(&self.columns, x);
                let mut color = [0.0_f64; 4];
                for (column, weight) in
                    [(first, 1.0 - share), (first + 1, share)].into_iter().filter(|(_, part)| *part > 0.0)
                {
                    let place = (x as f64 - self.columns[column]) / self.reach;
                    let [one, u, uu] = &curves[column];
                    for (channel, value) in color.iter_mut().enumerate() {
                        *value += weight * (one[channel] + place * (u[channel] + place * uu[channel]));
                    }
                }
                colors.push(color.map(|channel| channel as f32));
            }
        }
        colors
    }
}

/// Divides a stretch evenly into steps no longer than `spacing`. A short one has a single place in its middle.
fn places(start: usize, end: usize, spacing: f64) -> Vec<f64> {
    let (start, length) = (start as f64, (end - start) as f64);
    if length <= spacing {
        return vec![start + length / 2.0];
    }
    let steps = (length / spacing).ceil();
    (0..=steps as usize).map(|step| start + length * step as f64 / steps).collect()
}

/// The last place before a position, and how much the next one counts. Beyond the first and the last place only these
/// do.
fn between(places: &[f64], position: usize) -> (usize, f64) {
    let [first, second, ..] = places else { return (0, 0.0) };
    let steps = ((position as f64 - first) / (second - first)).clamp(0.0, (places.len() - 1) as f64);
    let index = (steps as usize).min(places.len() - 2);
    (index, steps - index as f64)
}

/// The pixels that surfaces are fitted to.
struct Sample<'a> {
    region: &'a Region,
    area: &'a Area,
    good: &'a [bool],
    reach: f64,
    /// Only every so many pixels are looked at.
    step: usize,
}

impl Sample<'_> {
    fn surface(&self, x: f64, y: f64) -> Option<Surface> {
        let window = |place: f64, start: usize, end: usize| -> Range<usize> {
            let first = (place - self.reach).max(start as f64) as usize;
            first..((place + self.reach) as usize + 1).min(end)
        };
        let columns = window(x, self.area.left, self.area.right);
        let rows = window(y, self.area.top, self.area.bottom);
        let mut surface: Option<Surface> = None;
        let mut doubt = DOUBT;
        for round in 0..ROUNDS {
            let (mut matrix, mut right, mut total) = ([[0.0; TERMS]; TERMS], [[0.0; 4]; TERMS], 0.0);
            for row in rows.clone().step_by(self.step) {
                let v = (row as f64 - y) / self.reach;
                for column in columns.clone().step_by(self.step) {
                    let index = row * self.region.width + column;
                    if !self.good[index] {
                        continue;
                    }
                    let u = (column as f64 - x) / self.reach;
                    let terms = [1.0, u, v, u * u, u * v, v * v];
                    let color = self.region.pixels[index].map(f64::from);
                    let weight = surface.as_ref().map_or(1.0, |surface| {
                        let share = deviation(surface, &terms, &color) / doubt;
                        (1.0 + share * share).powi(-2)
                    });
                    total += weight;
                    for (row, term) in terms.iter().enumerate() {
                        for (sum, other) in matrix[row].iter_mut().zip(&terms) {
                            *sum += weight * term * other;
                        }
                        for (sum, channel) in right[row].iter_mut().zip(color) {
                            *sum += weight * term * channel;
                        }
                    }
                }
            }
            if total < 8.0 {
                return surface;
            }
            // A curve only where it is certain.
            let stiffness = if round < 4 { 2e-3 } else { 2e-4 };
            for (index, row) in matrix.iter_mut().enumerate() {
                row[index] += total * if index < 3 { 1e-6 } else { stiffness };
            }
            surface = Some(solved(matrix, right)?);
            doubt = (doubt / 2.0).max(2.0);
        }
        surface
    }
}

/// How far a color is from a surface, in the channel where they differ most.
fn deviation(surface: &Surface, terms: &[f64; TERMS], color: &[f64; 4]) -> f64 {
    let mut expected = [0.0; 4];
    for (factors, term) in surface.iter().zip(terms) {
        for (sum, factor) in expected.iter_mut().zip(factors) {
            *sum += factor * term;
        }
    }
    expected.iter().zip(color).fold(0.0, |most, (a, b)| f64::max(most, (a - b).abs()))
}

/// Solves a system of equations by elimination. None if there is no single solution.
fn solved(mut matrix: [[f64; TERMS]; TERMS], mut right: Surface) -> Option<Surface> {
    for pivot in 0..TERMS {
        if matrix[pivot][pivot] < 1e-9 {
            return None;
        }
        for row in pivot + 1..TERMS {
            let (factors, known) = (matrix[pivot], right[pivot]);
            let factor = matrix[row][pivot] / factors[pivot];
            for (value, other) in matrix[row].iter_mut().zip(factors) {
                *value -= factor * other;
            }
            for (value, other) in right[row].iter_mut().zip(known) {
                *value -= factor * other;
            }
        }
    }
    for row in (0..TERMS).rev() {
        let mut known = [0.0; 4];
        for column in row + 1..TERMS {
            for (sum, value) in known.iter_mut().zip(right[column]) {
                *sum += matrix[row][column] * value;
            }
        }
        for (value, known) in right[row].iter_mut().zip(known) {
            *value = (*value - known) / matrix[row][row];
        }
    }
    Some(right)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture that a line of letters of the given size fills.
    fn region(width: usize, height: usize, size: usize, color: impl Fn(usize, usize) -> Color) -> Region {
        let pixels: Vec<Pixel> =
            (0..width * height).map(|index| rounded(&color(index % width, index / width))).collect();
        let whole = Area { top: 0, left: 0, bottom: height, right: width };
        let taken = vec![true; pixels.len()];
        Region { pixels, width, height, area: whole, frame: whole, size, scale: 2.0, taken, ends: [true; 4] }
    }

    #[test]
    fn surfaces_follow_a_curve_through_letters() {
        let (width, height) = (120, 50);
        let paper = |x: usize, y: usize| {
            let (x, y) = (x as f32, y as f32);
            [60.0 + x, 200.0 - 0.01 * x * x, 90.0 + 0.5 * x - 0.02 * (y - 20.0) * (y - 20.0), 255.0]
        };
        // Strokes over a quarter of the area.
        let is_letter = |x: usize, y: usize| (10..110).contains(&x) && (12..38).contains(&y) && x % 8 < 3;
        let color = |x: usize, y: usize| if is_letter(x, y) { [0.0, 0.0, 0.0, 255.0] } else { paper(x, y) };
        let region = region(width, height, 26, color);
        let surfaces = Surfaces::fit(&region, &region.whole(), &vec![true; width * height], 0).unwrap();
        for (index, color) in surfaces.colors(width, height).iter().enumerate() {
            let (x, y) = (index % width, index / width);
            assert!(distance(color, &paper(x, y)) < 1.0, "{color:?} at {x}, {y}");
        }
    }

    #[test]
    fn there_is_no_surface_without_pixels() {
        let region = region(20, 20, 16, |_, _| [9.0; 4]);
        assert!(Surfaces::fit(&region, &region.whole(), &[false; 400], 0).is_none());
    }

    #[test]
    fn places_are_spread_evenly() {
        assert_eq!(places(4, 10, 16.0), [7.0]);
        assert_eq!(places(0, 100, 40.0), [0.0, 100.0 / 3.0, 200.0 / 3.0, 100.0]);
        let places = [10.0, 20.0, 30.0];
        assert_eq!(between(&places, 0), (0, 0.0));
        assert_eq!(between(&places, 25), (1, 0.5));
        assert_eq!(between(&places, 90), (1, 1.0));
        assert_eq!(between(&places[..1], 90), (0, 0.0));
    }

    #[test]
    fn solves_equations() {
        let mut matrix = [[0.0; TERMS]; TERMS];
        for (index, row) in matrix.iter_mut().enumerate() {
            row[index] = 2.0 + index as f64;
            row[(index + 1) % TERMS] += 0.5;
            row[(index + TERMS - 1) % TERMS] += 0.5;
        }
        let expected: Surface = std::array::from_fn(|row| std::array::from_fn(|channel| (row * 3 + channel) as f64));
        let right: Surface = std::array::from_fn(|row| {
            std::array::from_fn(|channel| {
                (0..TERMS).map(|column| matrix[row][column] * expected[column][channel]).sum()
            })
        });
        let solution = solved(matrix, right).unwrap();
        let pairs = solution.as_flattened().iter().zip(expected.as_flattened());
        assert!(pairs.map(|(a, b)| (a - b).abs()).all(|difference: f64| difference < 1e-9));
        assert!(solved([[0.0; TERMS]; TERMS], right).is_none());
    }
}
