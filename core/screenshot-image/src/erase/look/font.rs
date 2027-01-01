//! From the places of letters to the size of the font.

use std::f64::consts::TAU;

use super::super::region::Area;

/// Where a letter begins and ends, in pixels from the top.
#[derive(Debug, Clone, Copy)]
pub(super) struct Ends {
    pub top: f64,
    pub bottom: f64,
}

impl Ends {
    pub fn height(&self) -> f64 {
        self.bottom - self.top
    }
}

/// How high the letters of San Francisco are compared with the size of the font: a small one with a flat top such as
/// "x", one with a round top, a "t", a capital, a round capital or a digit, a high letter such as "l", and the dot of
/// an "i". First at the sizes of running text, then at those of headings, each with what bold letters have on top.
const PROPORTIONS: [[f64; KINDS]; 4] = [
    [0.5264, 0.5356, 0.6626, 0.7046, 0.7212, 0.7354, 0.7451],
    [0.0112, 0.0137, 0.0034, 0.0, 0.0, 0.0078, 0.0337],
    [0.5078, 0.5176, 0.645, 0.7046, 0.7163, 0.7046, 0.7002],
    [0.0156, 0.0166, 0.0064, 0.0, 0.0, 0.0, 0.0391],
];
const KINDS: usize = 7;
const T: usize = 2;
const CAPITAL: usize = 3;
const DIGIT: usize = 4;
const HIGH: usize = 5;
const DOT: usize = 6;

/// How much of the letters for headings is in those of a size in points.
const HEADINGS: [(f64, f64); 4] = [(17.0, 0.0), (20.0, 0.2), (24.0, 0.82), (28.0, 1.0)];

/// How unlikely each kind of letter is, in the unit of the errors.
const RARITY: [f64; KINDS] = [0.05, 0.0, 0.15, 0.0, 0.05, 0.05, 0.15];

/// The greatest error of a letter that counts. Beyond that it is none of these, such as a bracket or an accent.
const WORST: f64 = 4.0;

/// The value at a place between the points of a line.
pub(super) fn interpolated(place: f64, points: &[(f64, f64)]) -> f64 {
    let after = points.partition_point(|(x, _)| *x <= place);
    match (after.checked_sub(1).map(|before| points[before]), points.get(after)) {
        (Some((x0, y0)), Some((x1, y1))) => y0 + (y1 - y0) * (place - x0) / (x1 - x0),
        (Some((_, y)), None) | (None, Some(&(_, y))) => y,
        (None, None) => 0.0,
    }
}

/// From the top of the highest character to the bottom of the lowest. Marks and Latin letters are smaller.
pub(super) fn dense_height(ends: &[Ends]) -> f64 {
    let highest = highest(ends);
    let characters = || ends.iter().filter(move |ends| ends.height() >= 0.8 * highest);
    let top = characters().map(|ends| ends.top).fold(f64::INFINITY, f64::min);
    let bottom = characters().map(|ends| ends.bottom).fold(f64::NEG_INFINITY, f64::max);
    if top < bottom { bottom - top } else { highest }
}

/// The height of capital letters in a font that has letters as high as these. `bold` is how much higher than their
/// outlines they were drawn, and `weight_at` is the weight they have if capitals are of a certain height.
///
/// Whatever is as high as capitals counts as such. Without high letters nobody can tell "on" from "OK", and since lines
/// of nothing but capitals or digits are far more frequent, the letters are taken for these.
pub(super) fn capital_height(ends: &[Ends], bold: f64, scale: f64, weight_at: &dyn Fn(f64) -> f64) -> f64 {
    let (highest, baseline) = (highest(ends), base(ends));
    let slack = 0.0525 * highest + 0.45;
    let (mut standing, mut hanging) = (Vec::new(), Vec::new());
    for ends in ends.iter().filter(|ends| ends.height() >= 0.4 * highest) {
        let height = baseline - ends.top - bold;
        if (ends.bottom - baseline).abs() <= slack {
            standing.push(height);
        }
        if ends.bottom - baseline > 0.16 * highest {
            hanging.push(height);
        }
    }

    // Letters of about the same height all lead to the same size.
    let mut heights: Vec<f64> = standing.iter().chain(&hanging).copied().filter(|height| *height > 0.0).collect();
    heights.sort_unstable_by(f64::total_cmp);
    heights.dedup_by(|next, height| *next - *height < 0.02 + 0.001 * *height);
    let mut best: Option<Fit> = None;
    for height in heights {
        for kind in [0, 1, CAPITAL, DIGIT, HIGH, T] {
            let mut size = height / PROPORTIONS[0][kind];
            for _ in 0..2 {
                size = height / proportions(size / scale, weight_at(size * PROPORTIONS[0][CAPITAL]))[kind];
            }
            let fit = Fit::new(size, scale, weight_at(size * PROPORTIONS[0][CAPITAL]), &standing, &hanging);
            if best.as_ref().is_none_or(|best| fit.cost < best.cost) {
                best = Some(fit);
            }
        }
    }
    best.map_or(highest - bold, |fit| fit.capital_height(&standing))
}

fn highest(ends: &[Ends]) -> f64 {
    ends.iter().map(Ends::height).fold(0.0, f64::max)
}

/// The line that letters stand on.
pub(super) fn base(ends: &[Ends]) -> f64 {
    let highest = highest(ends);
    let large: Vec<Ends> = ends.iter().copied().filter(|ends| ends.height() >= 0.5 * highest).collect();
    baseline(&large, highest)
}

/// The highest line that several letters stand on. Round ones reach a little below it, and some letters far.
fn baseline(ends: &[Ends], highest: f64) -> f64 {
    let mut bottoms: Vec<f64> = ends.iter().map(|ends| ends.bottom).collect();
    bottoms.sort_unstable_by(f64::total_cmp);
    let close = |bottom: f64| bottoms.iter().filter(move |other| (0.0..=0.3).contains(&(**other - bottom)));
    let is_shared = |bottom: f64, parts: usize| close(bottom).count() * parts >= bottoms.len();
    let first = bottoms.iter().copied().find(|bottom| is_shared(*bottom, 5));
    let Some(first) = first.or(bottoms.first().copied()) else { return 0.0 };
    // A few flat letters are enough next to many round ones.
    let highest_of_all = first - 0.03 * highest - 0.3;
    let flat = bottoms.iter().copied().find(|bottom| *bottom >= highest_of_all && is_shared(*bottom, 8));
    let line: Vec<f64> = close(flat.unwrap_or(first)).copied().collect();
    line[line.len() / 2]
}

/// How high each kind of letter is compared with the size of the font.
fn proportions(points: f64, weight: f64) -> [f64; KINDS] {
    let heading = interpolated(points, &HEADINGS);
    let bold = ((weight - 400.0) / 300.0).clamp(0.0, 1.3);
    let [text, bold_text, large, bold_large] = &PROPORTIONS;
    std::array::from_fn(|kind| {
        let (text, large) = (text[kind] + bold * bold_text[kind], large[kind] + bold * bold_large[kind]);
        text + heading * (large - text)
    })
}

/// A size of the font, and how well the letters go with it.
struct Fit {
    size: f64,
    proportions: [f64; KINDS],
    /// What the letters on the baseline are.
    kinds: Vec<usize>,
    cost: f64,
}

impl Fit {
    fn new(size: f64, scale: f64, weight: f64, standing: &[f64], hanging: &[f64]) -> Self {
        let proportions = proportions(size / scale, weight);
        let error = |height: f64, kind: usize| {
            ((height - proportions[kind] * size).abs() / (0.12 + 0.004 * height.abs())).min(WORST)
        };
        let (mut kinds, mut cost) = (Vec::with_capacity(standing.len()), 0.0);
        for height in standing {
            let errors = (0..KINDS).map(|kind| (error(*height, kind) + RARITY[kind], kind));
            let (least, kind) = errors.min_by(|a, b| a.0.total_cmp(&b.0)).unwrap_or((WORST, CAPITAL));
            kinds.push(kind);
            cost += least.min(WORST);
        }
        // Letters that go below the baseline are small ones.
        let mut has_small = kinds.iter().any(|kind| *kind < T);
        let has_high = kinds.iter().any(|kind| *kind >= T);
        let mut is_certain = false;
        for height in hanging {
            let least = error(*height, 0).min(error(*height, 1));
            is_certain |= least < 2.0;
            cost += 0.7 * least;
        }
        has_small |= is_certain;
        cost /= standing.len() as f64 + 0.7 * hanging.len() as f64;

        let share = |is_kind: &dyn Fn(usize) -> bool| {
            kinds.iter().filter(|kind| is_kind(**kind)).count() as f64 / kinds.len().max(1) as f64
        };
        if size / scale < 8.5 {
            cost += 0.5;
        }
        if !has_high && !is_certain {
            cost += 1.2;
        }
        if !has_small {
            cost += 0.5 * share(&|kind| matches!(kind, T | HIGH | DOT));
        }
        if share(&|kind| kind == T) > 0.5 {
            cost += 1.0;
        }
        Self { size, proportions, kinds, cost }
    }

    /// The height of the capitals there are, or what follows from the other letters.
    fn capital_height(&self, standing: &[f64]) -> f64 {
        let is_close =
            |height: f64, kind: usize| (height - self.proportions[kind] * self.size).abs() < 0.3 + 0.02 * height;
        let letters: Vec<(f64, usize)> = standing
            .iter()
            .copied()
            .zip(self.kinds.iter().copied())
            .filter(|(height, kind)| is_close(*height, *kind))
            .collect();
        let mut capitals: Vec<f64> =
            letters.iter().filter(|(_, kind)| *kind == CAPITAL).map(|(height, _)| *height).collect();
        if !capitals.is_empty() {
            capitals.sort_unstable_by(f64::total_cmp);
            return capitals[capitals.len() / 2];
        }
        let products = letters.iter().map(|(height, kind)| height * self.proportions[*kind]);
        let squares = letters.iter().map(|(_, kind)| self.proportions[*kind].powi(2));
        let size = if letters.is_empty() { self.size } else { products.sum::<f64>() / squares.sum::<f64>() };
        size * self.proportions[CAPITAL]
    }
}

/// Whether the middles of the letters lie in a grid as wide as the letters of a font for code. Letters that all have
/// the same width prove nothing.
pub(super) fn is_monospaced(boxes: &[Area], height: f64) -> bool {
    let letters: Vec<&Area> = boxes.iter().filter(|area| area.height() as f64 >= 0.3 * height).collect();
    let count = letters.len() as f64;
    let widths = || letters.iter().map(|area| area.width() as f64);
    let mean = widths().sum::<f64>() / count.max(1.0);
    let deviation = (widths().map(|width| (width - mean).powi(2)).sum::<f64>() / count.max(1.0)).sqrt();
    if letters.len() < 8 || widths().fold(0.0, f64::max) > 1.05 * height || deviation < 0.04 * mean {
        return false;
    }
    let middles: Vec<f64> = letters.iter().map(|area| (area.left + area.right) as f64 / 2.0).collect();
    // How well the middles agree on where in the grid they are, from 0 to 1.
    let agreement = |pitch: f64| {
        let angles = middles.iter().map(|middle| TAU * middle / pitch);
        let (sine, cosine) =
            angles.fold((0.0, 0.0), |(sine, cosine), angle| (sine + angle.sin(), cosine + angle.cos()));
        f64::hypot(sine, cosine) / count
    };
    (0..100).any(|step| agreement(height * (0.72 + 0.004 * f64::from(step))) > 0.95)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Letters on a baseline at 100 with these heights, and how far they go below it.
    fn ends(heights: &[(f64, f64)]) -> Vec<Ends> {
        heights.iter().map(|(height, below)| Ends { top: 100.0 - height, bottom: 100.0 + below }).collect()
    }

    fn capitals(heights: &[(f64, f64)]) -> f64 {
        capital_height(&ends(heights), 0.0, 2.0, &|_| 400.0)
    }

    #[test]
    fn capitals_are_measured() {
        // "Hxl", at 13 points.
        assert!((capitals(&[(18.32, 0.0), (13.69, 0.0), (19.12, 0.0)]) - 18.32).abs() < 0.01);
        assert!((capitals(&[(18.4, 0.0), (18.3, 0.0), (18.3, 0.0)]) - 18.3).abs() < 0.01);
    }

    #[test]
    fn capitals_follow_from_small_letters() {
        // "ago", where the "g" goes below the baseline, and "all".
        assert!((capitals(&[(13.93, 0.25), (13.93, 5.0), (13.93, 0.25)]) - 18.32).abs() < 0.5);
        assert!((capitals(&[(13.93, 0.25), (19.12, 0.0), (19.12, 0.0)]) - 18.32).abs() < 0.5);
        // Headings have other proportions.
        assert!((capitals(&[(34.53, 0.0), (47.9, 0.0), (35.2, 0.6)]) - 47.9).abs() < 0.5);
    }

    #[test]
    fn letters_of_one_height_count_as_capitals() {
        assert!((capitals(&[(13.7, 0.0), (13.7, 0.0), (13.7, 0.0)]) - 13.7).abs() < 0.3);
        assert!(capital_height(&[], 0.0, 2.0, &|_| 400.0).abs() < 0.01);
    }

    #[test]
    fn values_between_points_change_evenly() {
        let points = [(1.0, 10.0), (3.0, 20.0)];
        assert_eq!([0.0, 1.0, 2.0, 3.0, 9.0].map(|place| interpolated(place, &points)), [10.0, 10.0, 15.0, 20.0, 20.0]);
        assert_eq!(interpolated(1.0, &[]), 0.0);
    }

    #[test]
    fn a_grid_is_noticed() {
        let letters = |advance: &dyn Fn(usize) -> usize| -> Vec<Area> {
            let mut middle = 20;
            (0..14)
                .map(|index| {
                    middle += advance(index);
                    let half = 3 + index * 7 % 4;
                    Area { top: 10, left: middle - half, bottom: 30, right: middle + half }
                })
                .collect()
        };
        assert!(is_monospaced(&letters(&|_| 17), 20.0));
        assert!(is_monospaced(&letters(&|index| if index == 5 { 34 } else { 17 }), 20.0), "with a space");
        assert!(!is_monospaced(&letters(&|index| 12 + index * 5 % 11), 20.0));
        assert!(!is_monospaced(&letters(&|_| 17)[..5], 20.0));
    }
}
