//! Takes text off a screen, and tells what it looked like.
//!
//! Each line is studied on a copy of what is around it. First comes the paper, which is the page without anything on
//! it: flat colors are found exactly, colors that change evenly are fitted. What stands out from the paper is a mark,
//! and a few rules tell letters from borders, icons and the text of neighbors. On everything else letters are
//! recognized by their color, and what was behind them is made up from patches of what is around them.
//!
//! Nothing is written before every line has been read, so neither their order nor the number of threads matters.

mod flat;
mod gaps;
mod halo;
mod ink;
mod lines;
mod look;
mod marks;
mod membrane;
mod patches;
mod region;
mod runs;
mod seams;
mod shade;
mod smooth;
mod squares;
#[cfg(test)]
mod tests;
mod texture;

use std::ops::RangeInclusive;
use std::sync::{Mutex, PoisonError};

use crate::elements::Rect;
use crate::image::{ImageMut, InvalidArgument};
use crate::parallel;
use crate::pixel::{self, Pixel};
use marks::Marks;
use region::{Area, Patch, Region, Rows, letter_size};

pub use look::{TextLook, text_look};

/// Pixels per point.
const SCALES: RangeInclusive<f64> = 0.5..=8.0;

/// The greatest height of a line in points. A larger box is no line of text, and would take a lot of memory.
const HIGHEST: f64 = 240.0;

/// Pixels that are worth a thread, and how many are worked on at the same time. Each of them takes up to 90 bytes.
const SHARE: usize = 1 << 14;
const BUDGET: usize = 1 << 20;

/// How far around a line on a picture to look for something to fill it with, in pixels, on top of what was studied.
const MARGIN: usize = 32;

/// What was behind a line of text that is gone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Erased {
    /// There was no text to be seen, and nothing has changed.
    Nothing,
    /// One color.
    Flat,
    /// Colors that change evenly.
    Gradient,
    /// A photo or a pattern, which had to be made up.
    Texture,
}

/// Replaces the letters in all of the boxes by what seems to be behind them, and says for each box what that was.
/// Boxes may be a little too large, too small or off. Lines under the text that are part of the page, borders and icons
/// stay. `scale` is the number of pixels per point.
pub fn erase_text(image: &mut ImageMut<'_>, lines: &[Rect], scale: f64) -> Result<Vec<Erased>, InvalidArgument> {
    if !SCALES.contains(&scale) {
        return Err(InvalidArgument);
    }
    let places: Vec<Option<Area>> = lines.iter().map(|line| line_area(line, image, scale)).collect();
    // In the order of the page, and each of them once.
    let mut areas: Vec<Area> = places.iter().flatten().copied().collect();
    areas.sort_unstable();
    areas.dedup();

    let screen: &ImageMut<'_> = image;
    let sizes = areas.iter().map(|area| area.grown(letter_size(area, scale), screen.width(), screen.height()).size());
    let holes = each(areas.len(), workers(sizes), |index| {
        read(screen, &areas, index, scale).map_or(Hole::Nothing, |(region, reading)| reading.into_hole(&region))
    });
    for hole in &holes {
        if let Hole::Known(_, patch) = hole {
            patch.apply(image);
        }
    }

    let unknown: Vec<(Area, &[bool])> = holes
        .iter()
        .filter_map(|hole| if let Hole::Unknown(area, mask) = hole { Some((*area, mask.as_slice())) } else { None })
        .collect();
    let screen: &ImageMut<'_> = image;
    let threads = workers(unknown.iter().map(|(area, _)| area.grown(MARGIN, screen.width(), screen.height()).size()));
    let patches =
        each(unknown.len(), threads, |index| make_up(screen, &unknown, index, threads.div_ceil(unknown.len())));
    for patch in &patches {
        patch.apply(image);
    }

    let result = |place: &Option<Area>| {
        let index = place.and_then(|area| areas.binary_search(&area).ok());
        index.map_or(Erased::Nothing, |index| holes[index].kind())
    };
    Ok(places.iter().map(result).collect())
}

/// What has to go, and what comes in its place.
enum Hole {
    Nothing,
    Known(Erased, Patch),
    /// The pixels of an area that have to be made up.
    Unknown(Area, Vec<bool>),
}

impl Hole {
    fn kind(&self) -> Erased {
        match self {
            Self::Nothing => Erased::Nothing,
            Self::Known(kind, _) => *kind,
            Self::Unknown(..) => Erased::Texture,
        }
    }
}

/// What is known about the letters in a region.
struct Reading {
    kind: Erased,
    /// What the page looks like without the letters. On a picture this is only a guess.
    paper: Vec<Pixel>,
    marks: Marks,
    /// The letters together with their soft edges and shadows.
    hole: Vec<bool>,
    /// The colors that belong there. Empty on a picture.
    filling: Vec<Pixel>,
}

/// What one way to find the paper has to say about a line.
enum Finding {
    /// The paper is of another kind.
    Unfit,
    /// There is nothing but paper in the box.
    Nothing,
    Text(Box<Reading>),
}

impl Reading {
    fn into_hole(self, region: &Region) -> Hole {
        match self.kind {
            Erased::Texture => Hole::Unknown(region.area, self.hole),
            kind => Hole::Known(kind, Patch::new(&region.area, &self.hole, &self.filling)),
        }
    }

    /// Whether the letters or their light go on beyond the region.
    fn is_cut(&self, region: &Region) -> bool {
        let (width, height) = (region.width, region.height);
        let [left, top, right, bottom] = region.ends;
        let is_hole = |x: usize, y: usize| self.hole[y * width + x];
        (0..height).any(|y| (!left && is_hole(0, y)) || (!right && is_hole(width - 1, y)))
            || (0..width).any(|x| (!top && is_hole(x, 0)) || (!bottom && is_hole(x, height - 1)))
    }
}

/// The part of a box in the image that a line of text can be in.
fn line_area(line: &Rect, screen: &impl Rows, scale: f64) -> Option<Area> {
    let area = Area::clipped(line, screen.width(), screen.height())?;
    (letter_size(&area, scale) as f64 <= HIGHEST * scale).then_some(area)
}

/// Finds the letters in one of the boxes, trying the kinds of paper one after the other.
fn read(screen: &impl Rows, lines: &[Area], index: usize, scale: f64) -> Option<(Region, Box<Reading>)> {
    let region = |more: usize| Region::read(screen, lines, index, scale, more);
    // Soft light around the letters may reach far.
    let lit = || {
        let region = region(letter_size(&lines[index], scale));
        match flat::read(&region) {
            Finding::Text(reading) => Some((region, reading)),
            Finding::Unfit | Finding::Nothing => None,
        }
    };
    let close = region(0);
    match flat::read(&close) {
        Finding::Text(reading) if reading.is_cut(&close) => return lit().or(Some((close, reading))),
        Finding::Text(reading) => return Some((close, reading)),
        Finding::Nothing => return None,
        Finding::Unfit => drop(close),
    }
    let around = region(halo::reach(scale));
    match smooth::read(&around) {
        Finding::Text(reading) => return Some((around, reading)),
        Finding::Nothing => return None,
        Finding::Unfit => {}
    }
    lit().or_else(|| texture::read(&around).map(|reading| (around, reading)))
}

/// Fills the hole of one line on a picture. The holes of other lines are no source for it.
fn make_up(screen: &impl Rows, unknown: &[(Area, &[bool])], index: usize, workers: usize) -> Patch {
    let (area, mask) = unknown[index];
    let around = area.grown(MARGIN, screen.width(), screen.height());
    let width = around.width();
    let mut pixels = Vec::with_capacity(around.size());
    for y in around.top..around.bottom {
        pixels.extend_from_slice(&screen.row(y)[around.left..around.right]);
    }
    let mut holes = vec![false; pixels.len()];
    for (other, mask) in unknown {
        let Some(shared) = other.within(&around) else { continue };
        for y in shared.top..shared.bottom {
            let start = (y + around.top - other.top) * other.width() + shared.left + around.left - other.left;
            let row = &mut holes[y * width + shared.left..][..shared.width()];
            for (is_hole, is_set) in row.iter_mut().zip(&mask[start..]) {
                *is_hole |= is_set;
            }
        }
    }
    patches::fill(&mut pixels, &holes, width, workers);
    let (left, top) = (area.left - around.left, area.top - around.top);
    let rows = pixels.chunks_exact(width).skip(top).take(area.height());
    let colors: Vec<Pixel> = rows.flat_map(|row| &row[left..left + area.width()]).copied().collect();
    Patch::new(&area, mask, &colors)
}

/// The part of the paper that stands out from both of its neighbors in a row by a level or two. Dithering and film
/// grain do, while flat colors and plain gradients do not.
fn grain(pixels: &[Pixel], paper: &[Pixel], width: usize) -> f64 {
    const NEAR: u8 = 3;
    let (mut all, mut restless) = (0_usize, 0_usize);
    for (pixels, paper) in pixels.chunks_exact(width).zip(paper.chunks_exact(width)) {
        for (neighbors, paper) in pixels.windows(3).zip(&paper[1..]) {
            let (before, pixel, after) = (neighbors[0], neighbors[1], neighbors[2]);
            if pixel::difference(pixel, *paper) > NEAR {
                continue;
            }
            all += 1;
            let stands_out = |channel: usize| {
                let (before, level, after) = (before[channel], pixel[channel], after[channel]);
                let is_extreme = (level > before && level > after) || (level < before && level < after);
                is_extreme && level.abs_diff(before) <= NEAR && level.abs_diff(after) <= NEAR
            };
            restless += usize::from(pixel != before && pixel != after && (0..3).any(stands_out));
        }
    }
    restless as f64 / all.max(1) as f64
}

/// How many threads to use for regions of these sizes.
fn workers(sizes: impl Iterator<Item = usize>) -> usize {
    let (all, largest) = sizes.fold((0_usize, 1_usize), |(all, largest), size| (all + size, largest.max(size)));
    parallel::workers(all, SHARE).min((BUDGET / largest).max(1))
}

/// Does something for every number below `count`, on up to `workers` threads, and returns the results in order.
fn each<T: Send>(count: usize, workers: usize, work: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let results = Mutex::new(Vec::with_capacity(count));
    let (done, work) = (&results, &work);
    parallel::for_each(workers.min(count), 0..count, || {
        move |index: usize| {
            let result = work(index);
            done.lock().unwrap_or_else(PoisonError::into_inner).push((index, result));
        }
    });
    let mut results = results.into_inner().unwrap_or_else(PoisonError::into_inner);
    results.sort_unstable_by_key(|(index, _)| *index);
    results.into_iter().map(|(_, result)| result).collect()
}
