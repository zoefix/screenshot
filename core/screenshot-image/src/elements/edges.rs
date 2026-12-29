//! Straight edges: long stretches where one row or column of pixels differs from the next.

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};

use super::bits::{self, BitPlane};
use crate::image::Image;
use crate::parallel;
use crate::pixel::Pixel;

/// The smallest step between two colors that counts. Interfaces separate surfaces by hardly more than this.
const STEP: u8 = 4;

/// Lines a thread takes at a time, and pixels that are worth a thread.
const BAND: usize = 64;
const SHARE: usize = 1 << 18;

/// Places along an edge where its contrast is measured.
const SAMPLES: usize = 16;

/// An edge between two neighboring rows or columns; `position` is the second of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Edge {
    pub position: u16,
    pub start: u16,
    pub end: u16,
    /// The mean step across the edge.
    pub contrast: u8,
    /// Rounded corners the outline goes on with, one bit each: at the start and at the end toward larger positions,
    /// then the same toward smaller ones.
    corners: u8,
}

impl Edge {
    /// Whether a rounded corner follows the start and the end, toward larger or toward smaller positions.
    pub(super) fn round(&self, forward: bool) -> [bool; 2] {
        let corners = if forward { self.corners } else { self.corners >> 2 };
        [corners & 1 != 0, corners & 2 != 0]
    }
}

/// The horizontal and the vertical edges of a picture, each sorted by position.
pub(super) fn find(screen: &Image<'_>, scale: f64) -> (Vec<Edge>, Vec<Edge>) {
    let workers = parallel::workers(screen.width() * screen.height(), SHARE);
    let (above, beside) = changes(screen, workers);
    let (above_turned, beside_turned) = (above.transposed(workers), beside.transposed(workers));
    let limits = Limits::new(scale);
    let horizontal = Finder { edges: &above, crossing: &above_turned, along: &beside, limits };
    let vertical = Finder { edges: &beside_turned, crossing: &beside, along: &above_turned, limits };
    (
        horizontal.run(workers, |row, column| step(screen.row(row)[column], screen.row(row - 1)[column])),
        vertical.run(workers, |column, row| step(screen.row(row)[column], screen.row(row)[column - 1])),
    )
}

/// The largest difference between two colors in any channel.
fn step(a: Pixel, b: Pixel) -> u8 {
    a[0].abs_diff(b[0]).max(a[1].abs_diff(b[1])).max(a[2].abs_diff(b[2]))
}

/// Marks the pixels that differ from the one above them, and those that differ from the one on their left.
fn changes(screen: &Image<'_>, workers: usize) -> (BitPlane, BitPlane) {
    let mut above = BitPlane::new(screen.height(), screen.width());
    let mut beside = BitPlane::new(screen.height(), screen.width());
    let stride = above.stride();
    let bands = above.bands(BAND).zip(beside.bands(BAND)).enumerate();
    parallel::for_each(workers, bands, || {
        move |(band, (above, beside)): (usize, (&mut [u64], &mut [u64]))| {
            let lines = above.chunks_exact_mut(stride).zip(beside.chunks_exact_mut(stride));
            for (y, (above, beside)) in (band * BAND..).zip(lines) {
                let row = screen.row(y);
                if y > 0 {
                    for (word, (row, other)) in above.iter_mut().zip(row.chunks(64).zip(screen.row(y - 1).chunks(64))) {
                        *word = differences(row, other);
                    }
                }
                for (word, start) in beside.iter_mut().zip((0..row.len()).step_by(64)) {
                    // The very first pixel has nothing on its left.
                    let (first, end) = (start.max(1), row.len().min(start + 64));
                    *word = differences(&row[first..end], &row[first - 1..end - 1]) << (first - start);
                }
            }
        }
    });
    (above, beside)
}

/// A bit for each of up to 64 pixels that differ visibly from their counterparts.
fn differences(pixels: &[Pixel], others: &[Pixel]) -> u64 {
    // Most of a screen is flat.
    if pixels == others {
        return 0;
    }
    let mut bits = 0;
    for (index, (a, b)) in pixels.iter().zip(others).enumerate() {
        bits |= u64::from(step(*a, *b) >= STEP) << index;
    }
    bits
}

/// Lengths that depend on the scale, in pixels.
#[derive(Debug, Clone, Copy)]
struct Limits {
    /// The longest interruption of an edge.
    gap: usize,
    /// Anything shorter than this belongs to text and icons,
    long: usize,
    /// unless it is the outermost part of a circle or a capsule and has a rounded corner at both ends,
    short: usize,
    /// each of them reaching at least this far.
    round: usize,
    /// The farthest a rounded corner reaches, and how much it advances at most from one pixel to the next.
    corner: usize,
    advance: usize,
}

impl Limits {
    fn new(scale: f64) -> Self {
        let pixels = |points: f64| (points * scale).round() as usize;
        Self {
            gap: pixels(2.0),
            long: pixels(9.0),
            short: pixels(5.0),
            round: pixels(2.5),
            corner: pixels(40.0),
            advance: 4 + pixels(2.0),
        }
    }
}

/// A stretch of changes, small gaps included, and how much of it is no gap.
#[derive(Debug, Clone, Copy, Default)]
struct Run {
    start: usize,
    end: usize,
    covered: usize,
}

/// Looks for the edges in one direction.
struct Finder<'a> {
    /// The changes across the edges, a line for every position.
    edges: &'a BitPlane,
    /// The same changes, a line for every step along the edges.
    crossing: &'a BitPlane,
    /// The changes along the edges, a line for every position.
    along: &'a BitPlane,
    limits: Limits,
}

impl Finder<'_> {
    /// `step` measures the difference across a position, at a place along it.
    fn run(&self, workers: usize, step: impl Fn(usize, usize) -> u8 + Sync) -> Vec<Edge> {
        let found = Mutex::new(BTreeMap::new());
        let (bands, step, lines) = (&found, &step, self.edges.lines());
        parallel::for_each(workers, (1..lines).step_by(BAND), || {
            let mut line = vec![0; self.edges.stride()];
            move |first: usize| {
                let mut edges = Vec::new();
                for position in first..lines.min(first + BAND) {
                    self.isolate(position, &mut line);
                    self.collect(position, &line, step, &mut edges);
                }
                bands.lock().unwrap_or_else(PoisonError::into_inner).insert(first, edges);
            }
        });
        let bands = found.into_inner().unwrap_or_else(PoisonError::into_inner);
        bands.into_values().collect::<Vec<Vec<Edge>>>().concat()
    }

    /// The changes at a position, without those that go on at both neighboring positions: a gradient or a texture has
    /// no edges.
    fn isolate(&self, position: usize, line: &mut [u64]) {
        line.copy_from_slice(self.edges.line(position));
        if position + 1 < self.edges.lines() {
            let neighbors = self.edges.line(position - 1).iter().zip(self.edges.line(position + 1));
            for (word, (before, after)) in line.iter_mut().zip(neighbors) {
                *word &= !(before & after);
            }
        }
    }

    fn collect(&self, position: usize, line: &[u64], step: &impl Fn(usize, usize) -> u8, edges: &mut Vec<Edge>) {
        let mut run = Run::default();
        bits::for_each_stretch(line, |start, end| {
            // A piece shorter than the gap before or after it is no part of the edge.
            let longest = self.limits.gap.min(run.covered).min(end - start);
            if run.covered > 0 && start - run.end <= longest {
                run.end = end;
                run.covered += end - start;
            } else {
                edges.extend(self.judge(position, run, step));
                run = Run { start, end, covered: end - start };
            }
        });
        edges.extend(self.judge(position, run, step));
    }

    /// Whether a run is the edge of something and not a line of text or part of a photo.
    fn judge(&self, position: usize, run: Run, step: &impl Fn(usize, usize) -> u8) -> Option<Edge> {
        let length = run.end - run.start;
        if length < self.limits.short || run.covered * 10 < length * 9 {
            return None;
        }
        // A surface begins or ends here, so at least one side hardly changes along the edge.
        let unrest = |line: usize| self.along.count(line, run.start + 1..run.end);
        if unrest(position - 1).min(unrest(position)) * 10 > length {
            return None;
        }
        let forward = [self.corner(position, run, -1, true), self.corner(position, run, 1, true)];
        let backward = [self.corner(position, run, -1, false), self.corner(position, run, 1, false)];
        // Less than that is a notch, such as the end of a stroke of a letter.
        let round = |reach: usize| reach >= self.limits.round;
        if length < self.limits.long && !forward.into_iter().all(round) && !backward.into_iter().all(round) {
            return None;
        }
        let mut corners = 0;
        for (bit, reach) in forward.into_iter().chain(backward).enumerate() {
            corners |= u8::from(round(reach)) << bit;
        }
        let samples = SAMPLES.min(length);
        let place = |index: usize| run.start + index * length / samples;
        let total: usize = (0..samples).map(|index| usize::from(step(position, place(index)))).sum();
        Some(Edge {
            position: position as u16,
            start: run.start as u16,
            end: run.end as u16,
            contrast: (total / samples) as u8,
            corners,
        })
    }

    /// Follows the outline beyond the start (`outward` -1) or the end (1) of a run. Returns how far a rounded corner
    /// reaches there, turning toward larger or toward smaller positions, and 0 when there is none.
    fn corner(&self, position: usize, run: Run, outward: isize, forward: bool) -> usize {
        let mut line = if outward < 0 { run.start.checked_sub(1) } else { Some(run.end) };
        let (mut at, mut reach) = (position, 0);
        while let Some(index) = line.filter(|&index| index < self.crossing.lines() && reach < self.limits.corner) {
            let Some(next) = self.crossing.nearest(index, at, forward, self.limits.advance) else { break };
            at = next;
            reach += 1;
            line = index.checked_add_signed(outward);
        }
        // It goes about as far one way as the other.
        let depth = at.abs_diff(position);
        if reach.min(depth) * 3 >= reach.max(depth) { reach } else { 0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::elements::tests::Screen;

    const WHITE: [u8; 3] = [255; 3];
    const BLUE: [u8; 3] = [0, 122, 255];

    fn edges(screen: &Screen) -> (Vec<Edge>, Vec<Edge>) {
        find(&screen.image(), screen.scale as f64)
    }

    fn places(edges: &[Edge]) -> Vec<(u16, u16, u16)> {
        edges.iter().map(|edge| (edge.position, edge.start, edge.end)).collect()
    }

    #[test]
    fn a_rectangle_has_four_edges() {
        let mut screen = Screen::new(200, 100, 1, WHITE);
        screen.fill([70, 20, 90, 40], 0, BLUE);
        let (horizontal, vertical) = edges(&screen);
        assert_eq!(places(&horizontal), [(20, 70, 160), (60, 70, 160)]);
        assert_eq!(places(&vertical), [(70, 20, 60), (160, 20, 60)]);
        for edge in horizontal.iter().chain(&vertical) {
            assert_eq!(edge.contrast, 255);
            assert_eq!((edge.round(true), edge.round(false)), ([false; 2], [false; 2]));
        }
    }

    #[test]
    fn rounded_corners_turn_inwards() {
        let mut screen = Screen::new(200, 100, 2, WHITE);
        screen.fill([50, 20, 100, 40], 10, BLUE);
        let (horizontal, vertical) = edges(&screen);
        for [first, second] in [horizontal, vertical].map(|edges| <[Edge; 2]>::try_from(edges).unwrap()) {
            assert_eq!((first.round(true), first.round(false)), ([true; 2], [false; 2]));
            assert_eq!((second.round(true), second.round(false)), ([false; 2], [true; 2]));
        }
    }

    #[test]
    fn a_circle_has_an_edge_on_each_side() {
        let mut screen = Screen::new(100, 100, 2, WHITE);
        screen.fill([30, 30, 24, 24], 12, BLUE);
        let (horizontal, vertical) = edges(&screen);
        assert_eq!(horizontal.iter().map(|edge| edge.position).collect::<Vec<_>>(), [60, 108]);
        assert_eq!(vertical.iter().map(|edge| edge.position).collect::<Vec<_>>(), [60, 108]);
    }

    #[test]
    fn a_thin_line_has_two_edges() {
        let mut screen = Screen::new(200, 100, 1, WHITE);
        screen.fill([0, 50, 200, 1], 0, [225; 3]);
        let (horizontal, vertical) = edges(&screen);
        assert_eq!(places(&horizontal), [(50, 0, 200), (51, 0, 200)]);
        assert!(vertical.is_empty());
    }

    #[test]
    fn noise_and_gradients_have_no_edges() {
        let mut noise = Screen::new(200, 150, 1, WHITE);
        noise.scatter([0, 0, 200, 150]);
        assert_eq!(edges(&noise), (vec![], vec![]));

        let mut gradient = Screen::new(200, 150, 1, WHITE);
        for y in 0..150 {
            let level = y as u8;
            gradient.fill([0, y, 200, 1], 0, [level, 255 - level, 128]);
        }
        assert_eq!(edges(&gradient), (vec![], vec![]));
    }

    #[test]
    fn a_steep_ramp_has_edges_only_at_its_ends() {
        let mut screen = Screen::new(100, 60, 1, WHITE);
        for y in 20..60 {
            let level = 255 - 10 * (y.min(40) - 19) as u8;
            screen.fill([0, y, 100, 1], 0, [level; 3]);
        }
        let (horizontal, vertical) = edges(&screen);
        assert_eq!(places(&horizontal), [(20, 0, 100), (40, 0, 100)]);
        assert!(vertical.is_empty());
    }

    #[test]
    fn lines_of_text_have_no_edges() {
        let mut screen = Screen::new(300, 100, 1, WHITE);
        for letter in 0..40 {
            screen.fill([20 + letter * 6, 40, 2, 8], 0, [0; 3]);
            screen.fill([20 + letter * 6, 44, 4, 1], 0, [0; 3]);
        }
        assert_eq!(edges(&screen), (vec![], vec![]));
    }

    #[test]
    fn finds_the_edges_of_a_faint_surface() {
        let mut screen = Screen::new(200, 100, 1, WHITE);
        screen.fill([20, 20, 100, 50], 0, [251; 3]);
        let (horizontal, vertical) = edges(&screen);
        assert_eq!((horizontal.len(), vertical.len()), (2, 2));
    }
}
