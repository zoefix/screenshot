//! Text on flat colors, which is most of what there is on a screen. What was behind the letters is known exactly.

use super::marks::{Marks, Role, Tolerance};
use super::region::{Area, Region, flooded};
use super::runs::{Parts, Run};
use super::{Erased, Finding, Reading, gaps, grain};
use crate::pixel::{self, Pixel};

/// The largest difference to the paper that is no mark but a trace of something soft.
const SOFT: u8 = 2;

/// The largest difference between the pixels of a line that separates.
const ALIKE: u8 = 4;

/// The least part of the surroundings the paper has to fill, in percent.
const LEAST: usize = 25;

/// The largest part of the paper that may stand out from its neighbors by a level or two. Dithered paper is not flat.
const GRAIN: f64 = 0.03;

/// How far soft light around letters reaches beyond its last mark, in points.
const LIGHT: f64 = 8.0;

pub(super) fn read(region: &Region) -> Finding {
    let Some(paper) = Paper::find(region) else { return Finding::Unfit };
    let differences = region.pixels.iter().zip(&paper.colors).map(|(pixel, color)| pixel::difference(*pixel, *color));
    let contrast: Vec<u8> = differences.map(|difference| if difference > SOFT { difference } else { 0 }).collect();
    let marks = Marks::read(region, &paper.colors, &contrast, &Tolerance { line: ALIKE, neighbors_touch: true });
    if !marks.has_letters() {
        return if marks.are_few(region) { Finding::Nothing } else { Finding::Unfit };
    }
    // Letters that run into something else on a page that is not explained well: rather a photo.
    let lost = marks.share(|role| matches!(role, Role::Outside | Role::Tall));
    if paper.share < 0.7 && lost * 7.0 > 1.0 {
        return Finding::Unfit;
    }

    let traces = region.pixels.iter().zip(&paper.colors).zip(&contrast);
    let mut soft: Vec<bool> = traces.map(|((pixel, color), contrast)| pixel != color && *contrast == 0).collect();
    marks.add_traces(region, &mut soft);
    let steps = (LIGHT * region.scale).ceil() as usize;
    let hole = flooded(marks.letters(), region.width, steps, |index| soft[index]);
    let mut filling = paper.colors.clone();
    marks.continue_lines(region, &hole, &mut filling);
    Finding::Text(Box::new(Reading { kind: Erased::Flat, paper: paper.colors, marks, hole, filling }))
}

/// The page without anything on it.
struct Paper {
    colors: Vec<Pixel>,
    /// How much of what is right around the box it explains.
    share: f64,
}

/// Everything of one color that is connected.
#[derive(Clone, Copy, Default)]
struct Plate {
    area: Area,
    size: usize,
    /// Rows with a stretch longer than a letter, and the last of them, counted from 1.
    wide_rows: usize,
    last_wide: usize,
    /// How much of the outline of the box lies on it.
    outline: usize,
    is_paper: bool,
}

impl Plate {
    fn add(&mut self, run: &Run, long: usize) {
        self.area = if self.size == 0 { run.area() } else { self.area.joined(&run.area()) };
        self.size += run.length();
        if run.length() >= long && self.last_wide <= run.row {
            self.wide_rows += 1;
            self.last_wide = run.row + 1;
        }
    }
}

impl Paper {
    /// None unless the page is made of flat areas.
    fn find(region: &Region) -> Option<Self> {
        let (width, height, pixels) = (region.width, region.height, region.pixels.as_slice());
        let parts = Parts::new(width, height, |_| true, |index| pixels[index] == pixels[index - 1]);
        // Hardly two pixels are the same.
        if parts.runs.len() * 10 > pixels.len() * 7 {
            return None;
        }
        let parts = parts.joined(false, &[], |above, below| pixels[above] == pixels[below]);
        let plates = plates(region, &parts);

        let mut is_paper = vec![false; pixels.len()];
        let (mut first, mut is_single) = (None, true);
        for (index, run) in parts.runs.iter().enumerate() {
            if plates[parts.first(index)].is_paper {
                let run = run.pixels(width);
                let color = pixels[run.start];
                is_single &= *first.get_or_insert(color) == color;
                is_paper[run].fill(true);
            }
        }
        let first = first?;
        let colors = if is_single { vec![first; pixels.len()] } else { gaps::close(region, is_paper)? };

        let explained = pixels.iter().zip(&colors).filter(|(pixel, color)| pixel == color).count();
        if explained * 100 < pixels.len() * LEAST || grain(pixels, &colors, width) > GRAIN {
            return None;
        }
        let share = share_around(region, &colors);
        Some(Self { colors, share })
    }
}

/// How much of the ring around the box looks the way it is expected to.
fn share_around(region: &Region, colors: &[Pixel]) -> f64 {
    let ring = region.frame.grown(4, region.width, region.height);
    let (mut all, mut good) = (0_usize, 0_usize);
    for y in ring.top..ring.bottom {
        for x in (ring.left..ring.right).filter(|&x| !region.frame.contains(x, y)) {
            let index = y * region.width + x;
            all += 1;
            good += usize::from(region.pixels[index] == colors[index]);
        }
    }
    if all == 0 { 1.0 } else { good as f64 / all as f64 }
}

/// Decides which of the areas are paper: those the box stands on, and those too large for a part of a letter.
fn plates(region: &Region, parts: &Parts) -> Vec<Plate> {
    let (frame, most) = (region.frame, region.size + 6);
    let (long, thin) = (most * 5 / 4, (region.size / 8).max(3));
    let mut plates = vec![Plate::default(); parts.runs.len()];
    for (index, run) in parts.runs.iter().enumerate() {
        plates[parts.first(index)].add(run, long);
    }

    // The box may be a little too large or too small.
    for reach in 0..4 {
        let outline = frame.grown(reach, region.width, region.height);
        let mut length = 0;
        for y in outline.top..outline.bottom {
            let is_end = y == outline.top || y + 1 == outline.bottom;
            for index in parts.row(y) {
                let run = &parts.runs[index];
                let shared = if is_end {
                    run.area().shared_columns(&outline)
                } else {
                    let contains = |x: usize| usize::from(run.start <= x && x < run.end);
                    contains(outline.left) + contains(outline.right - 1)
                };
                plates[parts.first(index)].outline += shared;
                length += shared;
            }
        }
        for plate in &mut plates {
            // The page goes on beyond the box, a part of a letter that a wrong box has cut does not.
            let sides = [
                plate.area.left < frame.left || frame.left == 0,
                plate.area.top < frame.top || frame.top == 0,
                plate.area.right > frame.right || frame.right == region.width,
                plate.area.bottom > frame.bottom || frame.bottom == region.height,
            ];
            let surrounds = sides.into_iter().filter(|side| *side).count() >= 3;
            plate.is_paper |= plate.outline * 5 >= length * 2 && surrounds && plate.size * 3 >= frame.size();
            plate.outline = 0;
        }
    }
    for plate in plates.iter_mut().filter(|plate| plate.size > 0) {
        let height = plate.area.height();
        plate.is_paper |= plate.wide_rows > thin || (height >= long && plate.size * 2 >= height * most);
    }

    // The letters cut a stripe behind them into pieces. What sticks out at the sides has a color that other paper has.
    let color = |index: usize| region.pixels[parts.runs[index].pixels(region.width).start];
    let mut colors: Vec<Pixel> = (0..plates.len()).filter(|&index| plates[index].is_paper).map(color).collect();
    colors.sort_unstable();
    colors.dedup();
    for (index, plate) in plates.iter_mut().enumerate().filter(|(_, plate)| plate.size > 0) {
        let sticks_out = plate.area.left == 0 || plate.area.right == region.width;
        plate.is_paper |= sticks_out && plate.area.height() > thin && colors.binary_search(&color(index)).is_ok();
    }
    plates
}
