//! From likely pixels to the boxes around lines.

use std::mem::swap;

use screenshot_reading::Area;

use crate::tiles::Tile;

// As in the settings that come with the model.

/// From how much on a pixel is in the core of a line.
const PIXEL: f32 = 0.2;
/// The same for the average of a whole line.
const LINE: f32 = 0.45;
/// How much a line reaches beyond its core on all sides, as a multiple of the area of that over its edge.
const GROWTH: f32 = 1.4;

/// How likely each pixel is in the core of a line, from 0 to 255.
pub struct Map {
    pub width: usize,
    pub height: usize,
    likely: Vec<u8>,
}

/// Neighbours in a row that belong to a line.
struct Run {
    start: usize,
    end: usize,
    group: usize,
}

#[derive(Clone, Copy)]
struct Bounds {
    left: usize,
    top: usize,
    right: usize,
    bottom: usize,
}

/// Runs that hang together. Each points to another one of its group, and the last of them knows how far all of them
/// reach.
#[derive(Default)]
struct Groups {
    next: Vec<usize>,
    bounds: Vec<Bounds>,
}

impl Map {
    pub fn new(width: usize, height: usize) -> Self {
        Self { width, height, likely: vec![0; width * height] }
    }

    /// Takes over what counts of a part, from rows that are `stride` numbers long.
    pub fn take(&mut self, tile: &Tile, values: &[f32], stride: usize) {
        let (columns, rows) = tile.own.clone();
        let (left, top) = (tile.area.x as usize, tile.area.y as usize);
        for y in rows {
            let from = &values[(y - top) * stride + (columns.start - left)..][..columns.len()];
            let to = &mut self.likely[y * self.width + columns.start..][..columns.len()];
            for (likely, value) in to.iter_mut().zip(from) {
                *likely = (value * 255.0) as u8;
            }
        }
    }

    /// The boxes around all lines, from top to bottom.
    pub fn boxes(&self) -> Vec<Area> {
        let least = (PIXEL * 255.0) as u8;
        let mut groups = Groups::default();
        let (mut above, mut current): (Vec<Run>, Vec<Run>) = (Vec::new(), Vec::new());
        for (y, row) in self.likely.chunks_exact(self.width).enumerate() {
            current.clear();
            let mut x = 0;
            while let Some(gap) = row[x..].iter().position(|&likely| likely > least) {
                let start = x + gap;
                let length = row[start..].iter().position(|&likely| likely <= least);
                let end = length.map_or(row.len(), |length| start + length);
                let group = groups.add(Bounds { left: start, top: y, right: end, bottom: y + 1 });
                // Corners that touch are enough.
                for run in above.iter().filter(|run| run.start <= end && start <= run.end) {
                    groups.join(group, run.group);
                }
                current.push(Run { start, end, group });
                x = end;
            }
            swap(&mut above, &mut current);
        }
        let mut boxes: Vec<Area> = groups.all().filter_map(|core| self.line(core)).collect();
        boxes.sort_by(|a, b| a.y.total_cmp(&b.y));
        boxes
    }

    /// The whole line around its core, unless that is too small or too unlikely.
    fn line(&self, core: Bounds) -> Option<Area> {
        let (width, height) = (core.right - core.left, core.bottom - core.top);
        let rows = (core.top..core.bottom).map(|y| &self.likely[y * self.width + core.left..][..width]);
        let sum: usize = rows.flatten().map(|&likely| usize::from(likely)).sum();
        let content = (width * height) as f32;
        if width.min(height) < 3 || (sum as f32) < LINE * 255.0 * content {
            return None;
        }
        let more = GROWTH * content / (2 * (width + height)) as f32;
        let (x, y) = ((core.left as f32 - more).max(0.0), (core.top as f32 - more).max(0.0));
        let right = (core.right as f32 + more).min(self.width as f32);
        let bottom = (core.bottom as f32 + more).min(self.height as f32);
        Some(Area { x, y, width: right - x, height: bottom - y })
    }
}

impl Groups {
    fn add(&mut self, bounds: Bounds) -> usize {
        self.next.push(self.next.len());
        self.bounds.push(bounds);
        self.next.len() - 1
    }

    fn last(&mut self, mut group: usize) -> usize {
        while self.next[group] != group {
            self.next[group] = self.next[self.next[group]];
            group = self.next[group];
        }
        group
    }

    fn join(&mut self, group: usize, other: usize) {
        let (group, other) = (self.last(group), self.last(other));
        if group != other {
            self.next[other] = group;
            self.bounds[group] = self.bounds[group].with(self.bounds[other]);
        }
    }

    fn all(&self) -> impl Iterator<Item = Bounds> {
        (0..self.next.len()).filter(move |&group| self.next[group] == group).map(move |group| self.bounds[group])
    }
}

impl Bounds {
    fn with(self, other: Self) -> Self {
        Self {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tiles::tiles;

    /// Nine is as likely as it gets, and every other letter stands for nothing.
    fn map(rows: &[&str]) -> Map {
        let likely = rows.iter().flat_map(|row| row.chars().map(|letter| letter.to_digit(10).unwrap_or(0) as u8 * 28));
        Map { width: rows[0].len(), height: rows.len(), likely: likely.collect() }
    }

    #[test]
    fn a_line_reaches_beyond_its_core() {
        let boxes = map(&[
            "................",
            "................",
            "................",
            "................",
            "....99999999....",
            "....99999999....",
            "....99999999....",
            "....99999999....",
            "................",
            "................",
            "................",
            "................",
        ])
        .boxes();
        // 1.4 times 32 pixels over an edge of 24.
        let more = 1.4 * 32.0 / 24.0;
        let expected = Area { x: 4.0 - more, y: 4.0 - more, width: 8.0 + 2.0 * more, height: 4.0 + 2.0 * more };
        assert_eq!(boxes.len(), 1);
        let [x, y, width, height] = [
            (boxes[0].x, expected.x),
            (boxes[0].y, expected.y),
            (boxes[0].width, expected.width),
            (boxes[0].height, expected.height),
        ]
        .map(|(found, wanted)| (found - wanted).abs() < 1e-3);
        assert!(x && y && width && height, "{boxes:?}");
    }

    #[test]
    fn what_hangs_together_is_one_line() {
        let boxes = map(&[
            "999.......999",
            "999.......999",
            "9999999999999",
            "9999999999999",
            ".............",
            ".............",
            "999999.......",
            "999999.......",
            "999999.......",
        ])
        .boxes();
        assert_eq!(boxes.len(), 2);
        assert_eq!((boxes[0].x, boxes[0].y, boxes[0].width), (0.0, 0.0, 13.0));
        assert!(boxes[1].y > boxes[0].y && boxes[1].right() < 13.0);
    }

    #[test]
    fn leaves_out_what_is_small_or_unlikely() {
        assert!(map(&["99..", "99..", "....", "...9"]).boxes().is_empty());
        assert!(map(&["3333333", "3333333", "3333333", "3333333"]).boxes().is_empty());
        assert_eq!(map(&["5555555", "5555555", "5555555", "5555555"]).boxes().len(), 1);
    }

    #[test]
    fn parts_come_together_without_a_seam() {
        let (width, height) = (2000, 40);
        let mut map = Map::new(width, height);
        for tile in tiles(width, height, 1280, 32) {
            let stride = (tile.area.width as usize).next_multiple_of(32);
            let values: Vec<f32> = (0..stride * height)
                .map(|index| if (100..1900).contains(&(index % stride + tile.area.x as usize)) { 0.9 } else { 0.0 })
                .collect();
            map.take(&tile, &values, stride);
        }
        let boxes = map.boxes();
        assert_eq!(boxes.len(), 1);
        assert!(boxes[0].x < 100.0 && boxes[0].right() > 1900.0);
    }
}
