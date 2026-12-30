//! Stretches of pixels in the rows of a region, and the parts they make where they touch each other.

use std::ops::Range;

use super::region::Area;

/// Pixels beside each other that belong together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Run {
    pub row: usize,
    pub start: usize,
    pub end: usize,
}

impl Run {
    pub fn length(&self) -> usize {
        self.end - self.start
    }

    pub fn area(&self) -> Area {
        Area { top: self.row, left: self.start, bottom: self.row + 1, right: self.end }
    }

    /// Its pixels in a region of the given width.
    pub fn pixels(&self, width: usize) -> Range<usize> {
        self.row * width + self.start..self.row * width + self.end
    }
}

/// Runs in the order of the page. A part is known by the first of its runs.
pub(super) struct Parts {
    pub runs: Vec<Run>,
    /// Where the runs of each row begin, and where those of the last one end.
    rows: Vec<usize>,
    firsts: Vec<u32>,
    width: usize,
}

impl Parts {
    /// Finds the stretches of pixels that belong to anything. A run ends where a pixel does not continue the last one.
    pub fn new(
        width: usize,
        height: usize,
        belongs: impl Fn(usize) -> bool,
        continues: impl Fn(usize) -> bool,
    ) -> Self {
        let (mut runs, mut rows) = (Vec::new(), Vec::with_capacity(height + 1));
        for row in 0..height {
            rows.push(runs.len());
            let origin = row * width;
            let mut x = 0;
            while x < width {
                if !belongs(origin + x) {
                    x += 1;
                    continue;
                }
                let start = x;
                x += 1;
                while x < width && belongs(origin + x) && continues(origin + x) {
                    x += 1;
                }
                runs.push(Run { row, start, end: x });
            }
        }
        rows.push(runs.len());
        let firsts = (0..runs.len() as u32).collect();
        Self { runs, rows, firsts, width }
    }

    /// Joins runs one above the other, also those that only touch at a corner if `corners` is set. Two of them, given
    /// by their first pixels, have to be alike. Nothing is joined across the upper sides of the rows in `cuts`.
    pub fn joined(mut self, corners: bool, cuts: &[usize], alike: impl Fn(usize, usize) -> bool) -> Self {
        let reach = usize::from(corners);
        for row in (1..self.rows.len() - 1).filter(|row| !cuts.contains(row)) {
            let (mut above, mut below) = (self.rows[row - 1], self.rows[row]);
            while above < self.rows[row] && below < self.rows[row + 1] {
                let (upper, lower) = (self.runs[above], self.runs[below]);
                let touches = upper.start < lower.end + reach && lower.start < upper.end + reach;
                if touches && alike(upper.pixels(self.width).start, lower.pixels(self.width).start) {
                    self.join(above, below);
                }
                if upper.end < lower.end {
                    above += 1;
                } else {
                    below += 1;
                }
            }
        }
        for index in 0..self.firsts.len() {
            self.firsts[index] = self.firsts[self.firsts[index] as usize];
        }
        self
    }

    /// The runs of a row.
    pub fn row(&self, row: usize) -> Range<usize> {
        self.rows[row]..self.rows[row + 1]
    }

    /// The first run of the part that a run belongs to.
    pub fn first(&self, index: usize) -> usize {
        self.firsts[index] as usize
    }

    fn join(&mut self, one: usize, other: usize) {
        let (one, other) = (self.root(one), self.root(other));
        self.firsts[one.max(other)] = one.min(other) as u32;
    }

    fn root(&mut self, mut index: usize) -> usize {
        while self.first(index) != index {
            self.firsts[index] = self.firsts[self.first(index)];
            index = self.first(index);
        }
        index
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: usize = 8;

    /// The part each run belongs to.
    fn parts(picture: &[&str], corners: bool, cuts: &[usize]) -> Vec<usize> {
        let pixels: Vec<u8> = picture.concat().into_bytes();
        let parts = Parts::new(WIDTH, picture.len(), |index| pixels[index] != b'.', |_| true);
        let parts = parts.joined(corners, cuts, |above, below| pixels[above] == pixels[below]);
        (0..parts.runs.len()).map(|index| parts.first(index)).collect()
    }

    #[test]
    fn joins_what_touches() {
        let picture = ["xx..xx..", "x....x.x", "xxxxxx..", "......x."];
        assert_eq!(parts(&picture, false, &[]), [0, 0, 0, 0, 4, 0, 6]);
        assert_eq!(parts(&picture, true, &[]), [0, 0, 0, 0, 4, 0, 0]);
        assert_eq!(parts(&picture, true, &[2]), [0, 1, 0, 1, 4, 5, 5]);
    }

    #[test]
    fn keeps_apart_what_is_different() {
        assert_eq!(parts(&["xxx.....", "yyy.....", "yy.xx..."], true, &[]), [0, 1, 1, 3]);
    }

    #[test]
    fn a_run_ends_where_the_color_changes() {
        let pixels = b"aabbbacc";
        let parts = Parts::new(4, 2, |_| true, |index| pixels[index] == pixels[index - 1]);
        let ends: Vec<(usize, usize, usize)> = parts.runs.iter().map(|run| (run.row, run.start, run.end)).collect();
        assert_eq!(ends, [(0, 0, 2), (0, 2, 4), (1, 0, 1), (1, 1, 2), (1, 2, 4)]);
        assert_eq!((parts.row(0), parts.row(1)), (0..2, 2..5));
        assert_eq!(parts.runs[4].pixels(4), 6..8);
    }
}
