//! A picture, and parts of it in another size.

mod blend;

use std::borrow::Cow;

use screenshot_reading::{Area, Picture};

use self::blend::Blend;

/// From the top left, each pixel as blue, green, red, and a byte that nobody looks at.
#[derive(Debug, Clone, PartialEq)]
pub struct Pixels<'a> {
    pub width: usize,
    pub height: usize,
    /// Those of the picture itself, or of a part that was made out of it.
    bytes: Cow<'a, [u8]>,
}

impl<'a> From<&'a Picture> for Pixels<'a> {
    fn from(picture: &'a Picture) -> Self {
        let (width, height) = (picture.width() as usize, picture.height() as usize);
        Self { width, height, bytes: picture.pixels().into() }
    }
}

impl Pixels<'_> {
    pub fn row(&self, y: usize) -> &[u8] {
        &self.bytes[y * self.width * 4..][..self.width * 4]
    }

    /// A part of it, in another size if need be. What reaches beyond the picture repeats its last pixels.
    pub fn part(&self, area: Area, width: usize, height: usize) -> Pixels<'static> {
        let is_same_size = area.width == width as f32 && area.height == height as f32;
        let is_inside =
            area.x >= 0.0 && area.y >= 0.0 && area.right() <= self.width as f32 && area.bottom() <= self.height as f32;
        if is_same_size && is_inside && area.x.fract() == 0.0 && area.y.fract() == 0.0 {
            let (left, top) = (area.x as usize * 4, area.y as usize);
            let mut bytes = Vec::with_capacity(width * height * 4);
            (top..top + height).for_each(|y| bytes.extend_from_slice(&self.row(y)[left..left + width * 4]));
            return Pixels { width, height, bytes: bytes.into() };
        }

        let across = Blend::new(area.x, area.width, width, self.width);
        let down = Blend::new(area.y, area.height, height, self.height);
        // First the rows, of which only some are needed, then the columns.
        let rows = down.sources();
        let mut halfway = vec![0.0; rows.len() * width * 3];
        for (y, line) in rows.clone().zip(halfway.chunks_exact_mut(width * 3)) {
            let row = self.row(y);
            for (x, pixel) in line.chunks_exact_mut(3).enumerate() {
                let (first, shares) = across.of(x);
                for (share, source) in shares.iter().zip(row[first * 4..].chunks_exact(4)) {
                    for (sum, &color) in pixel.iter_mut().zip(source) {
                        *sum += share * f32::from(color);
                    }
                }
            }
        }
        let mut bytes = vec![255; width * height * 4];
        let mut sums = vec![0.0; width * 3];
        for (y, line) in bytes.chunks_exact_mut(width * 4).enumerate() {
            sums.fill(0.0);
            let (first, shares) = down.of(y);
            for (share, row) in shares.iter().zip(halfway[(first - rows.start) * width * 3..].chunks_exact(width * 3)) {
                for (sum, value) in sums.iter_mut().zip(row) {
                    *sum += share * value;
                }
            }
            for (pixel, sum) in line.chunks_exact_mut(4).zip(sums.chunks_exact(3)) {
                for (color, value) in pixel.iter_mut().zip(sum) {
                    *color = (value + 0.5) as u8;
                }
            }
        }
        Pixels { width, height, bytes: bytes.into() }
    }
}

#[cfg(test)]
pub mod testing {
    use super::Pixels;

    /// Each letter of a drawing is a pixel: dark for `#`, and light for everything else.
    pub fn drawn(rows: &[&str]) -> Pixels<'static> {
        let shade = |letter| if letter == '#' { [20, 20, 20, 255] } else { [240, 240, 240, 255] };
        let bytes = rows.iter().flat_map(|row| row.chars().flat_map(shade)).collect();
        Pixels { width: rows[0].chars().count(), height: rows.len(), bytes }
    }

    /// The same with every pixel so many times as large.
    pub fn enlarged(rows: &[&str], times: usize) -> Pixels<'static> {
        let wide = |row: &&str| row.chars().flat_map(|letter| std::iter::repeat_n(letter, times)).collect::<String>();
        let wide: Vec<String> = rows.iter().map(wide).collect();
        let all: Vec<&str> = wide.iter().flat_map(|row| std::iter::repeat_n(row.as_str(), times)).collect();
        drawn(&all)
    }
}

#[cfg(test)]
mod tests {
    use super::testing::{drawn, enlarged};
    use super::*;

    fn area(x: f32, y: f32, width: f32, height: f32) -> Area {
        Area { x, y, width, height }
    }

    #[test]
    fn a_part_has_the_same_pixels() {
        let picture = drawn(&["#..#", ".##.", "#.#."]);
        assert_eq!(picture.part(area(1.0, 1.0, 3.0, 2.0), 3, 2), drawn(&["##.", ".#."]));
        assert_eq!(picture.part(area(0.0, 0.0, 4.0, 3.0), 4, 3), picture);
    }

    #[test]
    fn colors_go_over_into_each_other() {
        let larger = drawn(&["#."]).part(area(0.0, 0.0, 2.0, 1.0), 4, 1);
        let shades: Vec<u8> = larger.row(0).chunks_exact(4).map(|pixel| pixel[0]).collect();
        // The first and the last one lie outside of the middles of both pixels.
        assert_eq!(shades, [20, 75, 185, 240]);
        let smaller = enlarged(&["#.#."], 4).part(area(0.0, 0.0, 16.0, 4.0), 4, 1);
        assert_eq!((smaller.width, smaller.height), (4, 1));
        let shades: Vec<u8> = smaller.row(0).chunks_exact(4).map(|pixel| pixel[1]).collect();
        assert!(shades[0] < 90 && shades[1] > 170 && shades[2] < 90 && shades[3] > 170, "{shades:?}");
    }

    #[test]
    fn what_reaches_beyond_repeats_the_edge() {
        let picture = drawn(&["#.", "#."]);
        let wider = picture.part(area(-2.0, 0.0, 6.0, 2.0), 6, 2);
        assert_eq!(wider, drawn(&["###...", "###..."]));
    }
}
