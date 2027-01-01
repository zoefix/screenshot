//! Fewer pixels for the same image. Each of them is the average of the area that it stands for, so thin lines do not
//! vanish.

use screenshot_image::{Pixel, parallel};

use crate::picture::zeros;

/// Pixels that are worth a thread.
const SHARE: usize = 1 << 18;

/// The largest size of the same shape that fits, but not larger than it is.
pub fn fitting(size: (u32, u32), limit: (u32, u32)) -> (u32, u32) {
    let (width, height) = (f64::from(size.0.max(1)), f64::from(size.1.max(1)));
    let factor = (f64::from(limit.0) / width).min(f64::from(limit.1) / height).min(1.0);
    let side = |length: f64| ((length * factor).round() as u32).max(1);
    (side(width), side(height))
}

/// What a pixel of the result stands for along one axis. In parts of the original's pixels, of which each has as many
/// as the result has pixels. That way all of this is exact.
#[derive(Debug, Clone, Copy)]
struct Span {
    first: usize,
    last: usize,
    /// The parts of the first pixel, of the last one, and of each one between them.
    head: u32,
    tail: u32,
    whole: u32,
}

impl Span {
    /// The one at `index` of `count`, which share `length` pixels.
    fn new(index: usize, count: usize, length: usize) -> Self {
        let (start, end) = (index * length, (index + 1) * length);
        let (first, last) = (start / count, (end - 1) / count);
        let is_single = first == last;
        let head = if is_single { length } else { (first + 1) * count - start };
        let tail = if is_single { 0 } else { end - last * count };
        Self { first, last, head: head as u32, tail: tail as u32, whole: count as u32 }
    }

    /// The pixels with their parts.
    fn parts(self) -> impl Iterator<Item = (usize, u32)> {
        (self.first..=self.last).map(move |at| match at {
            _ if at == self.first => (at, self.head),
            _ if at == self.last => (at, self.tail),
            _ => (at, self.whole),
        })
    }

    fn sum(self, line: &[Pixel]) -> [u32; 4] {
        let mut between = [0_u32; 4];
        for pixel in line.get(self.first + 1..self.last).unwrap_or_default() {
            for (sum, channel) in between.iter_mut().zip(pixel) {
                *sum += u32::from(*channel);
            }
        }
        let (first, last) = (line[self.first], line[self.last]);
        std::array::from_fn(|channel| {
            let ends = u32::from(first[channel]) * self.head + u32::from(last[channel]) * self.tail;
            ends + between[channel] * self.whole
        })
    }
}

/// `row` writes one row of the original. Neither side of the result may be longer than before. Nothing when there is
/// not enough memory.
pub fn shrink(from: (usize, usize), to: (usize, usize), row: impl Fn(usize, &mut [Pixel]) + Sync) -> Option<Vec<u8>> {
    let mut pixels = zeros(to.0 * to.1 * 4)?;
    let columns: Vec<Span> = (0..to.0).map(|x| Span::new(x, to.0, from.0)).collect();
    let share = 1.0 / (from.0 as f64 * from.1 as f64);
    let lines = pixels.chunks_exact_mut(to.0 * 4).enumerate();
    let (row, columns) = (&row, columns.as_slice());
    parallel::for_each(parallel::workers(from.0 * from.1, SHARE), lines, || {
        let mut line = vec![[0; 4]; from.0];
        let mut sums = vec![[0_u64; 4]; to.0];
        move |(y, out): (usize, &mut [u8])| {
            sums.fill([0; 4]);
            for (at, part) in Span::new(y, to.1, from.1).parts() {
                row(at, &mut line);
                for (sum, span) in sums.iter_mut().zip(columns) {
                    let across = span.sum(&line);
                    for (sum, value) in sum.iter_mut().zip(across) {
                        *sum += u64::from(value) * u64::from(part);
                    }
                }
            }
            for (pixel, sum) in out.as_chunks_mut::<4>().0.iter_mut().zip(&sums) {
                *pixel = sum.map(|sum| (sum as f64 * share + 0.5) as u8);
            }
        }
    });
    Some(pixels)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shrunk(pixels: &[Pixel], from: (usize, usize), to: (usize, usize)) -> Vec<Pixel> {
        let row = |y: usize, line: &mut [Pixel]| line.copy_from_slice(&pixels[y * from.0..][..from.0]);
        shrink(from, to, row).unwrap().as_chunks::<4>().0.to_vec()
    }

    #[test]
    fn keeps_the_shape_and_never_grows() {
        assert_eq!(fitting((3840, 2160), (400, 400)), (400, 225));
        assert_eq!(fitting((2160, 3840), (400, 400)), (225, 400));
        assert_eq!(fitting((100, 50), (400, 400)), (100, 50));
        assert_eq!(fitting((30_000, 10), (300, 300)), (300, 1));
        assert_eq!(fitting((50, 50), (0, 9)), (1, 1));
    }

    #[test]
    fn every_pixel_has_its_part_in_exactly_as_much_as_it_covers() {
        for (count, length) in [(1, 1), (1, 7), (3, 7), (5, 5), (4, 5), (999, 1000), (260, 3952), (1, 32_768)] {
            let mut parts = vec![0; length];
            for index in 0..count {
                let span = Span::new(index, count, length);
                assert_eq!(span.parts().map(|(_, part)| part as usize).sum::<usize>(), length);
                span.parts().for_each(|(at, part)| parts[at] += part as usize);
            }
            assert!(parts.iter().all(|&part| part == count), "{count} of {length}");
        }
    }

    #[test]
    fn averages_whole_and_partial_pixels() {
        let grey = |level: u8| [level, level, level, 255];
        let line = [0, 100, 200, 40].map(grey);
        assert_eq!(shrunk(&line, (4, 1), (2, 1)), [grey(50), grey(120)]);
        assert_eq!(shrunk(&line, (4, 1), (1, 1)), [grey(85)]);
        assert_eq!(shrunk(&line, (1, 4), (1, 2)), [grey(50), grey(120)]);
        assert_eq!(shrunk(&line, (2, 2), (1, 1)), [grey(85)]);
        assert_eq!(shrunk(&line, (4, 1), (4, 1)), line);
        // The one in the middle belongs to both.
        assert_eq!(shrunk(&[0, 90, 240].map(grey), (3, 1), (2, 1)), [grey(30), grey(190)]);
    }

    #[test]
    fn solid_and_premultiplied_pixels_stay_what_they_are() {
        let (from, to) = ((301, 203), (97, 64));
        assert!(shrunk(&vec![[255; 4]; 301 * 203], from, to).iter().all(|pixel| *pixel == [255; 4]));
        let glass: Vec<Pixel> = (0..301 * 203).map(|index| [(index % 90) as u8, 0, 90, 90]).collect();
        let small = shrunk(&glass, from, to);
        assert!(small.iter().all(|pixel| pixel[2..] == [90, 90] && pixel[0] <= 90));
    }

    /// Large enough for several threads.
    #[test]
    fn threads_do_not_get_in_each_others_way() {
        let (width, height) = (1200, 900);
        let pixels: Vec<Pixel> =
            (0..width * height).map(|index| [(index % width / 10) as u8, (index / width / 4) as u8, 7, 255]).collect();
        let small = shrunk(&pixels, (width, height), (120, 90));
        assert_eq!(small.len(), 120 * 90);
        for (index, pixel) in small.iter().enumerate() {
            let (x, y) = (index % 120, index / 120);
            // Of ten rows, four at a time are alike.
            let down = (y * 10..y * 10 + 10).map(|row| row / 4).sum::<usize>() as f64 / 10.0;
            assert_eq!(*pixel, [x as u8, down.round() as u8, 7, 255], "{x}, {y}");
        }
    }
}
