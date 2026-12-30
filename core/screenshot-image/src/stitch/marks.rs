//! What the stitcher remembers of a picture: a number wherever a line of pixels differs from the one before it.
//!
//! Lines run across the direction of scrolling, and bands along it. Parts that do not move with the page, such as a
//! video or a bar at the side, spoil only the bands they are in. Where nothing changes from line to line there is no
//! number, because empty paper looks the same at every place.

use std::ops::Range;

use crate::image::Image;
use crate::parallel;
use crate::pixel::Pixel;

/// The width of a band in points, and how many of them there are.
const BAND: f64 = 48.0;
const BANDS: [usize; 2] = [4, 16];

/// The strip at the far side that may have a scroll bar in it, in points. It is left out unless the page is narrow.
const SCROLL_BAR: f64 = 16.0;

/// Pixels that are worth a thread.
const SHARE: usize = 1 << 18;

/// Where the bands lie across the pictures of a page.
#[derive(Debug, Clone)]
pub(super) struct Layout {
    pub is_horizontal: bool,
    /// The number of lines, and the pixels in each of them.
    pub lines: usize,
    pub breadth: usize,
    /// Where each band begins, and where the last one ends.
    edges: Vec<usize>,
}

impl Layout {
    pub(super) fn new(width: usize, height: usize, is_horizontal: bool, scale: f64) -> Self {
        let (lines, breadth) = if is_horizontal { (width, height) } else { (height, width) };
        let bar = (SCROLL_BAR * scale).round() as usize;
        let used = if breadth > 4 * bar { breadth - bar } else { breadth };
        let count = (used as f64 / (BAND * scale)) as usize;
        let count = count.clamp(BANDS[0], BANDS[1]).min(used);
        let edges = (0..=count).map(|band| band * used / count).collect();
        Self { is_horizontal, lines, breadth, edges }
    }

    pub(super) fn bands(&self) -> usize {
        self.edges.len() - 1
    }
}

/// The marks of a picture, band after band.
#[derive(Debug, Clone)]
pub(super) struct Marks {
    lines: usize,
    /// Zero where a line looks like the one before it.
    marks: Vec<u32>,
}

impl Marks {
    pub(super) fn read(picture: &Image<'_>, layout: &Layout) -> Self {
        let Layout { is_horizontal, lines, edges, .. } = layout;
        let mut marks = vec![0; lines * layout.bands()];
        let workers = parallel::workers(picture.width() * picture.height(), SHARE);
        parallel::for_each(workers, marks.chunks_exact_mut(*lines).zip(edges.windows(2)), || {
            move |(marks, edges): (&mut [u32], &[usize])| {
                let strip = edges[0]..edges[1];
                if *is_horizontal {
                    for y in strip {
                        for (mark, pixel) in marks.iter_mut().zip(picture.row(y)) {
                            *mark = mix(*mark, u32::from_ne_bytes(*pixel));
                        }
                    }
                } else {
                    for (y, mark) in marks.iter_mut().enumerate() {
                        *mark = digest(&picture.row(y)[strip.clone()]);
                    }
                }
                keep_changes(marks);
            }
        });
        Self { lines: *lines, marks }
    }

    /// Made-up marks, a list for each band.
    #[cfg(test)]
    pub(super) fn from_bands(bands: &[Vec<u32>]) -> Self {
        Self { lines: bands[0].len(), marks: bands.concat() }
    }

    pub(super) fn lines(&self) -> usize {
        self.lines
    }

    /// Some lines of each band.
    pub(super) fn bands(&self, lines: &Range<usize>) -> Vec<&[u32]> {
        self.marks.chunks_exact(self.lines).map(|band| &band[lines.clone()]).collect()
    }
}

/// Replaces the number of each line by one for the change from the line before it.
fn keep_changes(marks: &mut [u32]) {
    let mut before = marks[0];
    marks[0] = 0;
    for mark in &mut marks[1..] {
        let line = *mark;
        *mark = if line == before { 0 } else { mix(before, line) | 1 };
        before = line;
    }
}

/// A number for some pixels. Others have a different one, but for one case in four billion.
fn digest(pixels: &[Pixel]) -> u32 {
    let (blocks, rest) = pixels.as_chunks::<8>();
    let mut lanes = [1, 2, 3, 4, 5, 6, 7, 8];
    for block in blocks {
        for (lane, pixel) in lanes.iter_mut().zip(block) {
            *lane = mix(*lane, u32::from_ne_bytes(*pixel));
        }
    }
    let rest = rest.iter().map(|pixel| u32::from_ne_bytes(*pixel));
    lanes.into_iter().chain(rest).fold(0, mix)
}

/// The step of xxHash.
#[inline(always)]
fn mix(hash: u32, value: u32) -> u32 {
    hash.wrapping_add(value.wrapping_mul(0x85EB_CA77)).rotate_left(13).wrapping_mul(0x9E37_79B1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bands_cover_everything_but_the_scroll_bar() {
        let layout = Layout::new(2000, 1600, false, 2.0);
        assert_eq!((layout.lines, layout.breadth, layout.bands()), (1600, 2000, 16));
        assert_eq!((layout.edges[0], layout.edges[16]), (0, 1968));
        let layout = Layout::new(2000, 300, true, 1.0);
        assert_eq!((layout.lines, layout.breadth, layout.bands()), (2000, 300, 5));
        assert_eq!(layout.edges[5], 284);
        assert_eq!(Layout::new(50, 90, false, 1.0).edges, [0, 12, 25, 37, 50]);
        assert_eq!(Layout::new(2, 90, false, 8.0).edges, [0, 1, 2]);
    }

    #[test]
    fn marks_only_changes_and_only_where_they_are() {
        const SIDE: usize = 100;
        let mut pixels = vec![[255; 4]; SIDE * SIDE];
        // Two dark lines, one after the other, in the third band of four.
        for y in 40..42 {
            pixels[y * SIDE + 60][0] = 0;
        }
        for is_horizontal in [false, true] {
            let turned: Vec<Pixel> = (0..SIDE * SIDE).map(|index| pixels[index % SIDE * SIDE + index / SIDE]).collect();
            let pixels = if is_horizontal { &turned } else { &pixels };
            let picture = Image::new(pixels.as_flattened(), SIDE, SIDE, SIDE * 4).unwrap();
            let marks = Marks::read(&picture, &Layout::new(SIDE, SIDE, is_horizontal, 1.0));
            let found: Vec<(usize, usize)> = marks
                .bands(&(0..SIDE))
                .into_iter()
                .enumerate()
                .flat_map(|(band, marks)| (0..SIDE).filter(move |&line| marks[line] != 0).map(move |line| (band, line)))
                .collect();
            assert_eq!(found, [(2, 40), (2, 42)], "horizontal: {is_horizontal}");
        }
    }

    #[test]
    fn the_same_change_has_the_same_mark_everywhere() {
        let row = |y: usize| if y % 20 < 5 { [10, 20, 30, 255] } else { [200, 210, 220, 255] };
        let pixels: Vec<Pixel> = (0..60 * 40).map(|index| row(index / 60)).collect();
        let picture = Image::new(pixels.as_flattened(), 60, 40, 240).unwrap();
        let marks = Marks::read(&picture, &Layout::new(60, 40, false, 1.0));
        assert_eq!(marks.lines(), 40);
        for band in marks.bands(&(0..40)) {
            assert!(band[5] != 0 && band[5] == band[25]);
            assert!(band[20] != 0 && band[20] != band[5]);
            assert_eq!(band.iter().filter(|&&mark| mark != 0).count(), 3);
        }
    }

    #[test]
    fn a_digest_notices_every_pixel() {
        let pixels: Vec<Pixel> = (0..37).map(|index| [index, 2 * index, 3 * index, 255]).collect();
        let digest_of_all = digest(&pixels);
        for index in 0..pixels.len() {
            for channel in 0..3 {
                let mut changed = pixels.clone();
                changed[index][channel] ^= 1;
                assert_ne!(digest(&changed), digest_of_all);
            }
        }
    }
}
