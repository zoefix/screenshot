//! What the stitcher remembers of a picture: a mark wherever a line of pixels differs from the one before it.
//!
//! Lines run across the direction of scrolling, and bands along it. Parts that do not move with the page, such as a
//! video or a bar at the side, spoil only the bands they are in. Where nothing changes from line to line there is no
//! mark, because empty paper looks the same at every place.
//!
//! There are two kinds of marks. Usually the same part of a page consists of the same pixels wherever it is, and a
//! number stands for them. Over colors that a display cannot show exactly the system puts a little noise, though, which
//! is different at every place. So rough marks consist of sums in which noise nearly disappears.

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

/// What stands for the change from one line to the next. The default stands for no change.
pub(super) trait Mark: Copy + Default + Send {
    fn is_there(self) -> bool;
    /// Whether both of them stand for the same, which may be no change.
    fn is_like(self, other: Self) -> bool;
}

/// A number for the pixels of both lines.
impl Mark for u32 {
    fn is_there(self) -> bool {
        self != 0
    }

    fn is_like(self, other: Self) -> bool {
        self == other
    }
}

/// Four sums over the pixels of the line before in the upper half, and those of this one in the lower half. Each takes
/// seven bits of a byte, and whatever is beyond them does not count. The eighth one is set, unless there is no change.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct RoughMark(u64);

impl RoughMark {
    const TOPS: u64 = 0x8080_8080_8080_8080;

    fn line(sums: Sums, pixels: usize) -> Self {
        // Noise of one in each channel of two pictures hardly ever adds up to this.
        let noise = (10.0 * (pixels as f64).sqrt()) as i32;
        // All of the pixels may be a little brighter as well.
        let units = [noise.max(3 * pixels as i32), noise, noise, noise];
        let bytes = sums.into_iter().zip(units).map(|(sum, unit)| 0x80 | (sum.div_euclid(unit) & 0x7F) as u64);
        Self(bytes.fold(0, |line, byte| line << 8 | byte))
    }

    fn after(self, before: Self) -> Self {
        if self.is_like(before) { Self::default() } else { Self(before.0 << 32 | self.0) }
    }
}

impl Mark for RoughMark {
    #[inline(always)]
    fn is_there(self) -> bool {
        self.0 != 0
    }

    /// Whether no sum differs by more than one. After the highest number comes the lowest one again.
    #[inline(always)]
    fn is_like(self, other: Self) -> bool {
        const ONES: u64 = 0x0101_0101_0101_0101;
        let difference = ((self.0 | Self::TOPS) - (other.0 & !Self::TOPS)) & !Self::TOPS;
        // From 0 to 2 when it is small enough, and with 125 more only then below 128.
        let shifted = (difference + ONES) & !Self::TOPS;
        ((shifted + 125 * ONES) | (self.0 ^ other.0)) & Self::TOPS == 0
    }
}

/// The first one has all pixels of a line in it as they are. In the others each channel of a pixel has a sign, so that
/// it matters where something is.
type Sums = [i32; 4];

/// The signs of a pixel in each sum, for so many pixels in a row that no pattern on a page fits them.
const SIGNS: [[[i32; 3]; 4]; 61] = {
    let mut signs = [[[1; 3]; 4]; 61];
    let (mut dice, mut index) = (0x9E37_79B9_u32, 0);
    while index < 61 * 9 {
        dice ^= dice << 13;
        dice ^= dice >> 17;
        dice ^= dice << 5;
        signs[index / 9][1 + index / 3 % 3][index % 3] = if dice >> 31 == 0 { 1 } else { -1 };
        index += 1;
    }
    signs
};

#[inline(always)]
fn add(sums: &mut Sums, pixel: &Pixel, signs: &[[i32; 3]; 4]) {
    for (sum, signs) in sums.iter_mut().zip(signs) {
        for (channel, sign) in pixel.iter().zip(signs) {
            *sum += i32::from(*channel) * sign;
        }
    }
}

/// The marks of a picture, band after band.
#[derive(Debug, Clone)]
pub(super) struct Marks<M = u32> {
    lines: usize,
    marks: Vec<M>,
}

impl Marks {
    pub(super) fn read(picture: &Image<'_>, layout: &Layout) -> Self {
        Self::of_bands(picture, layout, |marks, strip| {
            if layout.is_horizontal {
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
        })
    }
}

impl Marks<RoughMark> {
    pub(super) fn read_roughly(picture: &Image<'_>, layout: &Layout) -> Self {
        Self::of_bands(picture, layout, |marks, strip| {
            let pixels = strip.len();
            if layout.is_horizontal {
                let mut lines = vec![Sums::default(); marks.len()];
                for (y, signs) in strip.zip(SIGNS.iter().cycle()) {
                    for (sums, pixel) in lines.iter_mut().zip(picture.row(y)) {
                        add(sums, pixel, signs);
                    }
                }
                for (mark, sums) in marks.iter_mut().zip(lines) {
                    *mark = RoughMark::line(sums, pixels);
                }
            } else {
                for (y, mark) in marks.iter_mut().enumerate() {
                    let mut sums = Sums::default();
                    for block in picture.row(y)[strip.clone()].chunks(SIGNS.len()) {
                        for (pixel, signs) in block.iter().zip(&SIGNS) {
                            add(&mut sums, pixel, signs);
                        }
                    }
                    *mark = RoughMark::line(sums, pixels);
                }
            }
            let mut before = marks[0];
            for mark in marks {
                let line = *mark;
                *mark = line.after(before);
                before = line;
            }
        })
    }
}

impl<M: Mark> Marks<M> {
    /// `read` gets the place for the marks of a band, and where the band lies.
    fn of_bands(picture: &Image<'_>, layout: &Layout, read: impl Fn(&mut [M], Range<usize>) + Sync) -> Self {
        let Layout { lines, edges, .. } = layout;
        let mut marks = vec![M::default(); lines * layout.bands()];
        let workers = parallel::workers(picture.width() * picture.height(), SHARE);
        let read = &read;
        parallel::for_each(workers, marks.chunks_exact_mut(*lines).zip(edges.windows(2)), || {
            move |(marks, edges): (&mut [M], &[usize])| read(marks, edges[0]..edges[1])
        });
        Self { lines: *lines, marks }
    }

    /// Made-up marks, a list for each band.
    #[cfg(test)]
    pub(super) fn from_bands(bands: &[Vec<M>]) -> Self {
        Self { lines: bands[0].len(), marks: bands.concat() }
    }

    pub(super) fn lines(&self) -> usize {
        self.lines
    }

    /// Some lines of each band.
    pub(super) fn bands(&self, lines: &Range<usize>) -> Vec<&[M]> {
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
    fn rough_marks_are_alike_when_no_sum_differs_by_more_than_one() {
        let mark = |sums: [u8; 8]| RoughMark(u64::from_be_bytes(sums.map(|sum| sum | 0x80)));
        let usual = mark([0, 127, 60, 61, 1, 126, 9, 77]);
        assert!(usual.is_like(usual) && usual.is_like(mark([127, 0, 61, 60, 2, 125, 8, 78])));
        for index in 0..8 {
            for step in [2, 3, 64, 125, 126] {
                let mut sums = usual.0.to_be_bytes().map(|byte| byte & 0x7F);
                sums[index] = (sums[index] + step) % 128;
                assert!(!usual.is_like(mark(sums)) && !mark(sums).is_like(usual), "sum {index}, {step} more");
            }
        }
        let (some, none) = (mark([0; 8]), RoughMark::default());
        assert!(none.is_like(none) && !some.is_like(none) && !none.is_like(some));
        assert!(some.is_there() && !none.is_there());
    }

    #[test]
    fn rough_marks_do_not_see_noise() {
        let layout = |is_horizontal: bool| Layout::new(200, 200, is_horizontal, 1.0);
        let picture = |noise: bool, is_horizontal: bool| -> Vec<Pixel> {
            let line = |line: usize| if line % 20 < 5 { [10, 20, 30, 255] } else { [201, 211, 221, 255] };
            let pixel = |index: usize| {
                let pixel = line(if is_horizontal { index % 200 } else { index / 200 });
                let shift = if noise { (index * 7 % 13 % 3) as u8 } else { 1 };
                [pixel[0] + shift - 1, pixel[1] + 1 - shift, pixel[2] + shift - 1, 255]
            };
            (0..200 * 200).map(pixel).collect()
        };
        for is_horizontal in [false, true] {
            let marks = [false, true].map(|noise| {
                let pixels = picture(noise, is_horizontal);
                let image = Image::new(pixels.as_flattened(), 200, 200, 800).unwrap();
                Marks::read_roughly(&image, &layout(is_horizontal))
            });
            for (clean, noisy) in marks[0].marks.iter().zip(&marks[1].marks) {
                assert!(clean.is_like(*noisy), "{clean:?} {noisy:?}");
            }
            let changes = marks[1].bands(&(0..200))[0].iter().filter(|mark| mark.is_there()).count();
            assert_eq!(changes, 19, "horizontal: {is_horizontal}");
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
