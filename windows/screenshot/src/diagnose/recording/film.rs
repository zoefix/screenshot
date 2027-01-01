//! What can be seen in a finished movie.

use std::path::{Path, PathBuf};

use super::super::tour::{Done, Tour};
use super::page::COLORS;
use crate::geometry::Area;
use crate::recorder::{self, Insight};

/// `strip` is how many pictures of it to look at, and their width and height.
pub fn open(movie: &Path, strip: (u32, u32, u32)) -> Done<Insight> {
    recorder::look_into(movie, strip).map_err(|problem| format!("the movie cannot be opened: {problem:?}"))
}

/// The average color of a part of one of the pictures, as red, green and blue. The part goes from 0 to 1.
pub fn color(insight: &Insight, picture: u32, [left, top, right, bottom]: [f64; 4]) -> [u8; 3] {
    let (_, width, height) = insight.strip;
    let start = (picture * width * height) as usize;
    let range = |from: f64, to: f64, side: u32| {
        let first = ((from * f64::from(side)) as u32).min(side.saturating_sub(1));
        first..((to * f64::from(side)).ceil() as u32).clamp(first + 1, side.max(first + 1))
    };
    let (mut sums, mut count) = ([0_u64; 3], 0);
    for y in range(top, bottom, height) {
        for x in range(left, right, width) {
            let at = (start + (y * width + x) as usize) * 4;
            let pixel = insight.pixels.get(at..at + 3).unwrap_or(&[0; 3]);
            (0..3).for_each(|part| sums[part] += u64::from(pixel[2 - part]));
            count += 1;
        }
    }
    sums.map(|sum| (sum / count.max(1)) as u8)
}

pub fn distance(one: [u8; 3], other: [u8; 3]) -> u32 {
    one.iter().zip(other).map(|(&a, b)| u32::from(a.abs_diff(b))).sum()
}

/// Which of the colors of the page can be seen in a part of the pictures, one after the other.
pub fn colors(insight: &Insight, part: [f64; 4]) -> Vec<usize> {
    let nearest = |color: [u8; 3]| (0..COLORS.len()).min_by_key(|&index| distance(color, COLORS[index]));
    let mut seen: Vec<usize> = (0..insight.strip.0).filter_map(|at| nearest(color(insight, at, part))).collect();
    seen.dedup();
    seen
}

/// Where something is in a movie of all of `place`, from 0 to 1.
pub fn share(area: Area, place: Area) -> [f64; 4] {
    let share = |at: i32, from: i32, side: i32| f64::from(at - from) / f64::from(side.max(1));
    [
        share(area.left, place.left, place.width()),
        share(area.top, place.top, place.height()),
        share(area.right, place.left, place.width()),
        share(area.bottom, place.top, place.height()),
    ]
}

/// The file that is finished next. Whoever keeps pictures gets it as well.
pub fn finished(tour: &Tour<'_>, name: &str) -> Done<PathBuf> {
    let movie = PathBuf::from(tour.app.wait_for_words("movie ")?);
    if let Some(folder) = tour.pictures {
        let copy = folder.join(format!("{} {name}.mp4", tour.index + 1));
        std::fs::copy(&movie, copy).map_err(|error| format!("the movie cannot be copied: {error}"))?;
    }
    Ok(movie)
}
