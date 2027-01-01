//! The shape of the pointer, as the system delivers it apart from the picture of a display.

/// No pointer is larger, in pixels.
const LONGEST: u32 = 1024;

/// How a shape changes what is below it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// The more a pixel covers, the larger its last number.
    Cover,
    /// Pixels take the place of what is below them if their last number is 0. All others turn around the bits that they
    /// have themselves, so black ones do nothing.
    Mask,
}

/// Blue, green, red and one more number for each pixel, without gaps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shape {
    pub kind: Kind,
    pub size: (u32, u32),
    pub pixels: Vec<u8>,
}

/// As the system calls them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    /// A bit for each pixel that says whether the picture stays, and below all of them another one that turns it
    /// around.
    Monochrome,
    Color,
    MaskedColor,
}

impl Shape {
    /// `height` counts the rows of both halves if there are two, and `stride` is from one row to the next in bytes.
    /// None if that does not fit together.
    pub fn read(layout: Layout, (width, height): (u32, u32), stride: u32, bytes: &[u8]) -> Option<Self> {
        let is_sensible = (1..=LONGEST).contains(&width) && (1..=LONGEST * 2).contains(&height);
        let (wide, stride) = (width as usize, stride as usize);
        let bits = if layout == Layout::Monochrome { 1 } else { 32 };
        if !is_sensible || stride < (wide * bits).div_ceil(8) || bytes.len() < stride * height as usize {
            return None;
        }
        let rows = bytes.chunks(stride);
        if layout != Layout::Monochrome {
            let pixels = rows.take(height as usize).flat_map(|row| &row[..wide * 4]).copied().collect();
            let kind = if layout == Layout::Color { Kind::Cover } else { Kind::Mask };
            return Some(Self { kind, size: (width, height), pixels });
        }
        let half = height as usize / 2;
        let is_set = |row: &[u8], x: usize| row[x / 8] & (128 >> (x % 8)) != 0;
        let pixels = rows.clone().take(half).zip(rows.skip(half)).flat_map(|(stays, turns)| {
            (0..wide).flat_map(move |x| {
                let value = if is_set(turns, x) { 255 } else { 0 };
                [value, value, value, if is_set(stays, x) { 255 } else { 0 }]
            })
        });
        Some(Self { kind: Kind::Mask, size: (width, height / 2), pixels: pixels.collect() }).filter(|_| half > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn black_and_white_pointers_become_masks() {
        // Two rows of ten pixels, and the same again. Rows begin at even bytes.
        let bytes = [0b0011_0000, 0, 0xff, 0xff, 0b0101_0000, 0b0100_0000, 0, 0];
        let shape = Shape::read(Layout::Monochrome, (10, 4), 2, &bytes).unwrap();
        assert_eq!((shape.kind, shape.size, shape.pixels.len()), (Kind::Mask, (10, 2), 80));
        let pixel = |x: usize, y: usize| <[u8; 4]>::try_from(&shape.pixels[(y * 10 + x) * 4..][..4]).unwrap();
        // Black, white, as it is, and turned around.
        assert_eq!([pixel(0, 0), pixel(1, 0)], [[0, 0, 0, 0], [255, 255, 255, 0]]);
        assert_eq!([pixel(2, 0), pixel(3, 0)], [[0, 0, 0, 255], [255, 255, 255, 255]]);
        assert_eq!([pixel(9, 0), pixel(9, 1)], [[255, 255, 255, 0], [0, 0, 0, 255]]);
    }

    #[test]
    fn colored_pointers_stay_as_they_are() {
        let bytes: Vec<u8> = (0..24).collect();
        let shape = Shape::read(Layout::Color, (2, 2), 12, &bytes).unwrap();
        assert_eq!(shape.pixels, [0, 1, 2, 3, 4, 5, 6, 7, 12, 13, 14, 15, 16, 17, 18, 19]);
        assert_eq!(shape.kind, Kind::Cover);
        assert_eq!(Shape::read(Layout::MaskedColor, (2, 2), 12, &bytes).unwrap().kind, Kind::Mask);
    }

    #[test]
    fn nothing_is_read_beyond_the_end() {
        assert!(Shape::read(Layout::Color, (2, 2), 8, &[0; 15]).is_none());
        assert!(Shape::read(Layout::Color, (2, 2), 7, &[0; 100]).is_none());
        assert!(Shape::read(Layout::Color, (0, 2), 8, &[0; 100]).is_none());
        assert!(Shape::read(Layout::Color, (2, 100_000), 8, &[0; 100]).is_none());
        assert!(Shape::read(Layout::Monochrome, (8, 1), 1, &[0; 100]).is_none());
    }
}
