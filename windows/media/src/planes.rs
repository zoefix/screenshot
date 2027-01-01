//! What the graphics card does with pictures everywhere else, for computers without one: other sizes, and the format
//! that encoders take.

use crate::fitting::Area;

/// The weights of all pixels that become one add up to this.
const WHOLE: u32 = 1 << 12;

/// Brightness, blue and red in BT.709 with the limited range of video, as parts of 65,536 for each of blue, green and
/// red.
const LUMA: [i32; 3] = [4064, 40_254, 11_966];
const BLUE: [i32; 3] = [28_784, -22_188, -6596];
const RED: [i32; 3] = [-2639, -26_145, 28_784];

/// Blue, green, red, and a byte that means nothing.
type Pixel = [u8; 4];

/// Pixels in memory, whose rows may be further apart than they are long.
#[derive(Debug, Clone, Copy)]
pub struct Pixels<'a> {
    pub bytes: &'a [u8],
    /// From one row to the next, in bytes.
    pub stride: usize,
    pub size: (u32, u32),
}

impl Pixels<'_> {
    fn row(&self, y: usize) -> &[Pixel] {
        let length = self.size.0 as usize * 4;
        self.bytes.get(y * self.stride..).and_then(|rest| rest.get(..length)).unwrap_or_default().as_chunks().0
    }
}

/// The pixels that become one: the first of them, and how much each of them counts.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Span {
    first: usize,
    weights: Vec<u32>,
}

/// For every pixel of a line those of a longer or shorter one that it stands for.
fn spans(source: u32, target: u32) -> Vec<Span> {
    let step = f64::from(source) / f64::from(target);
    let span = |index: u32| {
        let (from, to) = (f64::from(index) * step, (f64::from(index + 1) * step).min(source.into()));
        let first = (from.floor() as u32).min(source - 1);
        let last = (to.ceil() as u32).clamp(first + 1, source);
        // What is left of the whole for the next one, so that nothing gets lost by rounding.
        let share = |until: u32| (((f64::from(until).min(to) - from) / (to - from)) * f64::from(WHOLE)).round() as u32;
        let weights = (first..last).map(|pixel| {
            let before = if pixel == first { 0 } else { share(pixel) };
            let after = if pixel + 1 == last { WHOLE } else { share(pixel + 1) };
            after - before
        });
        Span { first: first as usize, weights: weights.collect() }
    };
    (0..target).map(span).collect()
}

/// Gives pictures another size.
#[derive(Debug)]
struct Scaler {
    source: (u32, u32),
    target: (u32, u32),
    columns: Vec<Span>,
    rows: Vec<Span>,
    /// A row of sums for each color.
    sums: Vec<[u32; 3]>,
}

impl Scaler {
    fn new(source: (u32, u32), target: (u32, u32)) -> Self {
        let sums = vec![[0; 3]; target.0 as usize];
        Self { source, target, columns: spans(source.0, target.0), rows: spans(source.1, target.1), sums }
    }

    /// One row of the result.
    fn row(&mut self, source: &Pixels<'_>, y: usize, out: &mut [Pixel]) {
        if self.source == self.target {
            let row = source.row(y);
            out[..row.len()].copy_from_slice(row);
            return;
        }
        self.sums.fill([0; 3]);
        let span = &self.rows[y];
        for (row, weight) in (span.first..).zip(&span.weights) {
            let pixels = source.row(row);
            for (sums, column) in self.sums.iter_mut().zip(&self.columns) {
                let mut across = [0; 3];
                for (pixel, share) in pixels.iter().skip(column.first).zip(&column.weights) {
                    for (sum, value) in across.iter_mut().zip(pixel) {
                        *sum += u32::from(*value) * share;
                    }
                }
                for (sum, value) in sums.iter_mut().zip(across) {
                    *sum += value * weight;
                }
            }
        }
        for (pixel, sums) in out.iter_mut().zip(&self.sums) {
            let [blue, green, red] = sums.map(|sum| ((sum + (1 << 23)) >> 24) as u8);
            *pixel = [blue, green, red, 255];
        }
    }
}

/// Makes NV12 of pictures: the brightness of all pixels, and behind it the color of every four of them.
#[derive(Debug)]
pub struct Planes {
    scaler: Scaler,
    movie: (u32, u32),
    /// Where the picture goes, at even numbers. Everything around it is black.
    target: Area,
    upper: Vec<Pixel>,
    lower: Vec<Pixel>,
}

impl Planes {
    /// `source` is the size of the pictures that come.
    pub fn new(source: (u32, u32), movie: (u32, u32), target: Area) -> Self {
        let row = vec![[0; 4]; target.width as usize];
        Self { scaler: Scaler::new(source, target.size()), movie, target, upper: row.clone(), lower: row }
    }

    /// How many bytes a picture of this size takes.
    pub fn length((width, height): (u32, u32)) -> usize {
        width as usize * height as usize / 2 * 3
    }

    /// `nv12` has the length of a picture of the movie.
    pub fn convert(&mut self, source: &Pixels<'_>, nv12: &mut [u8]) {
        let width = self.movie.0 as usize;
        let (luma, chroma) = nv12.split_at_mut(width * self.movie.1 as usize);
        if self.target != Area::whole(self.movie) {
            luma.fill(16);
            chroma.fill(128);
        }
        let Area { left, top, width: wide, height: high } = self.target;
        let (left, top, wide) = (left as usize, top as usize, wide as usize);
        for y in (0..high as usize).step_by(2) {
            self.scaler.row(source, y, &mut self.upper);
            self.scaler.row(source, y + 1, &mut self.lower);
            for (row, pixels) in [(top + y, &self.upper), (top + y + 1, &self.lower)] {
                let target = &mut luma[row * width + left..][..wide];
                for (value, pixel) in target.iter_mut().zip(pixels) {
                    *value = part(pixel, &LUMA, 16);
                }
            }
            let target = &mut chroma[(top + y) / 2 * width + left..][..wide];
            let pairs = self.upper.as_chunks::<2>().0.iter().zip(self.lower.as_chunks::<2>().0);
            for (colors, (upper, lower)) in target.as_chunks_mut::<2>().0.iter_mut().zip(pairs) {
                let pixel = average(upper, lower);
                *colors = [part(&pixel, &BLUE, 128), part(&pixel, &RED, 128)];
            }
        }
    }
}

fn part(pixel: &Pixel, weights: &[i32; 3], offset: i32) -> u8 {
    let sum: i32 = pixel.iter().zip(weights).map(|(value, weight)| i32::from(*value) * weight).sum();
    (((sum + (1 << 15)) >> 16) + offset) as u8
}

fn average(upper: &[Pixel; 2], lower: &[Pixel; 2]) -> Pixel {
    std::array::from_fn(|color| {
        let sum: u32 = upper.iter().chain(lower).map(|pixel| u32::from(pixel[color])).sum();
        ((sum + 2) / 4) as u8
    })
}

/// A picture in another size: BGRA without gaps. None of it is transparent.
pub fn scaled(source: &Pixels<'_>, size: (u32, u32)) -> Vec<u8> {
    let mut scaler = Scaler::new(source.size, size);
    let mut pixels = vec![[0; 4]; size.0 as usize * size.1 as usize];
    for (y, row) in pixels.chunks_mut(size.0 as usize).enumerate() {
        scaler.row(source, y, row);
    }
    pixels.into_iter().flat_map(|[blue, green, red, _]| [blue, green, red, 255]).collect()
}

/// As large as a picture may be if none of its sides is longer than this.
pub fn small((width, height): (u32, u32), longest: u32) -> (u32, u32) {
    let factor = (f64::from(longest) / f64::from(width.max(height).max(1))).min(1.0);
    let side = |length: u32| ((f64::from(length) * factor).round() as u32).max(1);
    (side(width), side(height))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture of a single color, with something else between the rows.
    fn plain(color: [u8; 3], (width, height): (u32, u32)) -> (Vec<u8>, usize) {
        let row = [color[0], color[1], color[2], 9].repeat(width as usize);
        let bytes: Vec<u8> = (0..height).flat_map(|_| [row.as_slice(), &[77; 8]].concat()).collect();
        (bytes, row.len() + 8)
    }

    fn nv12(color: [u8; 3], source: (u32, u32), movie: (u32, u32), target: Area) -> Vec<u8> {
        let (bytes, stride) = plain(color, source);
        let mut out = vec![1; Planes::length(movie)];
        Planes::new(source, movie, target).convert(&Pixels { bytes: &bytes, stride, size: source }, &mut out);
        out
    }

    #[test]
    fn colors_are_those_of_video() {
        let size = (4, 2);
        // Blue, green, red: and then what becomes of them.
        for (color, [luma, blue, red]) in [
            ([0, 0, 0], [16, 128, 128]),
            ([255, 255, 255], [235, 128, 128]),
            ([0, 0, 255], [63, 102, 240]),
            ([0, 255, 0], [173, 42, 26]),
            ([255, 0, 0], [32, 240, 118]),
        ] {
            let out = nv12(color, size, size, Area::whole(size));
            assert_eq!(out, [luma, luma, luma, luma, luma, luma, luma, luma, blue, red, blue, red], "{color:?}");
        }
    }

    #[test]
    fn everything_around_the_picture_is_black() {
        let target = Area { left: 2, top: 2, width: 2, height: 2 };
        let out = nv12([255; 3], (10, 10), (6, 6), target);
        let bright: Vec<usize> = out.iter().enumerate().filter(|(_, value)| **value == 235).map(|(at, _)| at).collect();
        assert_eq!(bright, [14, 15, 20, 21]);
        assert_eq!((out[0], out[36..].iter().all(|value| *value == 128)), (16, true));
    }

    #[test]
    fn weights_add_up() {
        for (source, target) in [(10, 3), (3, 10), (1920, 1919), (5120, 640), (7, 7), (1, 5), (16_384, 2)] {
            let spans = spans(source, target);
            assert_eq!(spans.len(), target as usize);
            for Span { first, weights } in &spans {
                assert_eq!(weights.iter().sum::<u32>(), WHOLE, "{source} to {target}");
                assert!(first + weights.len() <= source as usize && !weights.is_empty());
            }
            assert!(spans.windows(2).all(|pair| pair[0].first <= pair[1].first));
        }
        assert_eq!(spans(4, 2)[1], Span { first: 2, weights: vec![2048, 2048] });
    }

    #[test]
    fn pictures_become_smaller_and_larger() {
        let bytes: Vec<u8> = [[0, 0, 0, 255], [100, 200, 40, 255], [50, 50, 50, 255], [150, 250, 90, 255]].concat();
        let source = Pixels { bytes: &bytes, stride: 8, size: (2, 2) };
        assert_eq!(scaled(&source, (1, 1)), [75, 125, 45, 255]);
        assert_eq!(scaled(&source, (2, 2)), bytes);
        let large = scaled(&source, (4, 4));
        assert_eq!((&large[..4], &large[8..12], &large[60..]), (&bytes[..4], &bytes[4..8], &bytes[12..]));
    }

    #[test]
    fn small_pictures_keep_their_shape() {
        assert_eq!(small((3840, 2160), 640), (640, 360));
        assert_eq!(small((100, 5000), 640), (13, 640));
        assert_eq!((small((300, 200), 640), small((16_000, 1), 640)), ((300, 200), (640, 1)));
    }

    #[test]
    fn too_few_bytes_do_no_harm() {
        let source = Pixels { bytes: &[1; 20], stride: 16, size: (4, 4) };
        assert_eq!(scaled(&source, (2, 2)).len(), 16);
        let mut out = vec![0; 24];
        Planes::new((4, 4), (4, 4), Area::whole((4, 4))).convert(&source, &mut out);
    }
}
