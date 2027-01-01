//! What the letters of a line look like: their color, their size, how heavy they are, and whether all are equally wide.
//!
//! Nothing is known about the text itself. The sizes of the letters tell which of them are capitals, going by the
//! proportions of San Francisco, and the thickness of the strokes tells the weight. The system draws letters a little
//! bolder than their outlines are, light ones on a dark background more than dark ones, which is taken off first.

mod font;
mod strokes;

use super::ink::median;
use super::marks::{Kind, stacked};
use super::region::{Area, Region};
use super::runs::Parts;
use super::{Reading, SCALES, line_area, read};
use crate::elements::Rect;
use crate::image::Image;
use font::Ends;

/// The least part of a pixel that has to be ink to connect it with its neighbors, and to count as drawn at all.
const SOLID: f32 = 0.4;
const VISIBLE: f32 = 0.1;

/// How many letters are enough to tell the height.
const ENOUGH: usize = 250;

/// Weights for how thick the strokes are compared with the height. Between them the weight changes evenly.
const LATIN_WEIGHTS: [(f64, f64); 7] =
    [(0.121, 400.0), (0.136, 450.0), (0.1505, 500.0), (0.162, 550.0), (0.1722, 600.0), (0.187, 650.0), (0.202, 700.0)];

/// The same for Chinese, Japanese and Korean: strokes are thinner there, and it matters how many a character has.
const DENSE_WEIGHTS: [(f64, f64); 7] =
    [(0.0765, 400.0), (0.085, 450.0), (0.0925, 500.0), (0.0985, 550.0), (0.104, 600.0), (0.1115, 650.0), (0.12, 700.0)];

/// How a line of text looks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TextLook {
    /// Red, green and blue of the letters, as they were drawn and not as thin strokes appear.
    pub color: [u8; 3],
    /// The same of what is behind them, on average.
    pub background: [u8; 3],
    /// Of a font that looks like it: 400 is regular, 500 medium, 600 semibold and 700 bold.
    pub weight: f64,
    /// Of capital letters, or from the top to the bottom of the characters in Chinese, Japanese and Korean, in pixels.
    pub height: f64,
    /// The line that the letters stand on, in pixels from the top of the image. None in Chinese, Japanese and Korean.
    pub base: Option<f64>,
    /// Whether all letters take up the same space. Only if there is no doubt.
    pub is_monospaced: bool,
    /// The smallest box around everything that is drawn.
    pub ink: Rect,
}

/// Measures the text in a box, or returns none if there is none to be seen. `scale` is the number of pixels per point,
/// and `is_dense` says that most of the text is Chinese, Japanese or Korean.
pub fn text_look(screen: &Image<'_>, line: Rect, scale: f64, is_dense: bool) -> Option<TextLook> {
    if !SCALES.contains(&scale) {
        return None;
    }
    let area = line_area(&line, screen, scale)?;
    let (region, reading) = read(screen, &[area], 0, scale)?;
    let letters = Letters::new(&region, &reading)?;
    let boxes = letters.boxes();
    if boxes.is_empty() {
        return None;
    }
    let ends: Vec<Ends> = boxes.iter().take(ENOUGH).map(|area| letters.ends(area)).collect();
    let (height, weight) = if is_dense { letters.dense_size(&ends) } else { letters.latin_size(&ends, scale) };
    let is_monospaced = !is_dense && font::is_monospaced(&boxes, height + letters.boldness(height));
    Some(TextLook {
        color: letters.color.map(|channel| channel.round() as u8),
        background: letters.background.map(|channel| channel as u8),
        weight,
        height,
        base: (!is_dense).then(|| letters.area.top as f64 + font::base(&ends)),
        is_monospaced,
        ink: letters.ink()?,
    })
}

/// The letters without their color: how much of each pixel they cover.
struct Letters {
    shares: Vec<f32>,
    width: usize,
    /// Red, green and blue.
    color: [f32; 3],
    background: [f32; 3],
    /// Where the pixels are in the image.
    area: Area,
}

impl Letters {
    fn new(region: &Region, reading: &Reading) -> Option<Self> {
        let pixels = region.pixels.iter().zip(&reading.paper).zip(&reading.marks.kinds);
        let (mut levels, mut differences) = ([[0; 256]; 3], Vec::new());
        for (index, ((pixel, paper), _)) in pixels.enumerate().filter(|(_, (_, kind))| **kind == Kind::Letter) {
            let (color, paper) = ([pixel[2], pixel[1], pixel[0]], [paper[2], paper[1], paper[0]]);
            for (levels, channel) in levels.iter_mut().zip(paper) {
                levels[usize::from(channel)] += 1;
            }
            let (color, paper) = (color.map(f32::from), paper.map(f32::from));
            differences.push((index, color, paper, minus(&color, &paper)));
        }

        // The ink is the color farthest away from the paper, in the direction in which most of the strong ones are.
        let size = |shift: &[f32; 3]| shift.iter().fold(0.0_f32, |most, value| most.max(value.abs()));
        let peak = differences.iter().map(|(.., shift)| size(shift)).fold(0.0, f32::max);
        differences.retain(|(.., shift)| size(shift) > 0.0);
        let strong = || differences.iter().filter(move |(.., shift)| size(shift) >= 0.6 * peak);
        let mut direction = [0.0; 3];
        for (.., shift) in strong() {
            direction = plus(&direction, shift);
        }
        let mut reached: Vec<f32> = strong().map(|(.., shift)| dot(shift, &direction)).collect();
        if reached.is_empty() {
            return None;
        }
        // Not the very last one, which may be a fluke.
        let rank = (reached.len() / 50).max(2).min(reached.len() - 1);
        let top = *reached.select_nth_unstable_by(rank, |a, b| b.total_cmp(a)).1;
        let (mut sum, mut count) = ([0.0; 3], 0.0);
        for (_, color, ..) in strong().filter(|(.., shift)| dot(shift, &direction) >= 0.97 * top) {
            sum = plus(&sum, color);
            count += 1.0;
        }
        let color = sum.map(|sum| sum / f32::max(count, 1.0));

        let mut shares = vec![0.0; region.pixels.len()];
        for (index, _, paper, shift) in &differences {
            let contrast = minus(&color, paper);
            shares[*index] = (dot(shift, &contrast) / dot(&contrast, &contrast).max(100.0)).clamp(0.0, 1.0);
        }
        let background = levels.map(|levels| median(&levels) as f32);
        Some(Self { shares, width: region.width, color, background, area: region.area })
    }

    fn is_light(&self) -> bool {
        self.color.iter().sum::<f32>() > self.background.iter().sum::<f32>()
    }

    /// How much thicker and higher than their outlines the system draws letters of a height, in pixels.
    fn boldness(&self, height: f64) -> f64 {
        (height * if self.is_light() { 0.044 } else { 0.0164 }).min(0.6)
    }

    /// The height of capital letters, and the weight.
    fn latin_size(&self, ends: &[Ends], scale: f64) -> (f64, f64) {
        let stroke = strokes::usual_thickness(&self.shares, self.width);
        let weight_at = |height: f64| {
            let height = height.max(1.0);
            font::interpolated((stroke - self.boldness(height)) / height, &LATIN_WEIGHTS)
        };
        let highest = ends.iter().map(Ends::height).fold(0.0, f64::max);
        let height = font::capital_height(ends, self.boldness(highest), scale, &weight_at).max(1.0);
        (height, weight_at(height))
    }

    /// The height of the characters, and the weight.
    fn dense_size(&self, ends: &[Ends]) -> (f64, f64) {
        let measured = font::dense_height(ends);
        let bold = self.boldness(measured);
        let height = (measured - bold).max(1.0);
        // Small counters fill up, most of all in light text.
        let blur = if self.is_light() { 6.1 } else { 1.5 } / (height * height);
        let stroke = strokes::mean_thickness(&self.shares, self.width);
        (height, font::interpolated((stroke - bold) / height - blur, &DENSE_WEIGHTS))
    }

    /// The boxes of the letters from left to right. Letters that touch each other share one.
    fn boxes(&self) -> Vec<Area> {
        let height = self.shares.len() / self.width;
        let is_solid = |index: usize| self.shares[index] > SOLID;
        let parts = Parts::new(self.width, height, is_solid, |_| true).joined(true, &[], |_, _| true);
        let mut areas: Vec<Option<Area>> = vec![None; parts.runs.len()];
        for (index, run) in parts.runs.iter().enumerate() {
            let area = &mut areas[parts.first(index)];
            *area = Some(area.map_or(run.area(), |area| area.joined(&run.area())));
        }
        stacked(areas.into_iter().flatten().enumerate()).into_iter().map(|(area, _)| area).collect()
    }

    /// Where a letter begins and ends, to a fraction of a pixel: rows that are only partly covered count as much as
    /// they are.
    fn ends(&self, area: &Area) -> Ends {
        let row = |y: usize| self.shares[y * self.width..][area.left..area.right].iter().copied().fold(0.0, f32::max);
        let height = self.shares.len() / self.width;
        let peak = (area.top..area.bottom).map(row).fold(0.0, f32::max);
        let is_full = |y: &usize| row(*y) >= 0.9 * peak;
        let first = (area.top..area.bottom).find(is_full).unwrap_or(area.top);
        let last = (area.top..area.bottom).rfind(is_full).unwrap_or(area.top);
        let partly = |rows: &mut dyn Iterator<Item = usize>| -> f64 {
            let shares = rows.take(3).map(row).take_while(|share| *share >= 0.04);
            shares.map(|share| f64::from(share / peak)).sum()
        };
        Ends {
            top: first as f64 - partly(&mut (0..first).rev()),
            bottom: (last + 1) as f64 + partly(&mut (last + 1..height)),
        }
    }

    /// The box around everything that is drawn, in the image.
    fn ink(&self) -> Option<Rect> {
        let visible = self.shares.iter().enumerate().filter(|(_, share)| **share > VISIBLE);
        let pixels = visible.map(|(index, _)| {
            let (x, y) = (index % self.width, index / self.width);
            Area { top: y, left: x, bottom: y + 1, right: x + 1 }
        });
        let ink = Area::around(pixels)?;
        Some(Rect {
            x: (self.area.left + ink.left) as i32,
            y: (self.area.top + ink.top) as i32,
            width: ink.width() as i32,
            height: ink.height() as i32,
        })
    }
}

fn minus(a: &[f32; 3], b: &[f32; 3]) -> [f32; 3] {
    std::array::from_fn(|channel| a[channel] - b[channel])
}

fn plus(a: &[f32; 3], b: &[f32; 3]) -> [f32; 3] {
    std::array::from_fn(|channel| a[channel] + b[channel])
}

fn dot(a: &[f32; 3], b: &[f32; 3]) -> f32 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}
