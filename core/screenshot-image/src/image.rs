use std::fmt;

use crate::pixel::{self, Pixel};

/// The longest side an image may have: far beyond any screen, and small enough that no size derived from it overflows.
pub(crate) const MAX_SIDE: usize = 1 << 20;

const PIXEL_BYTES: usize = size_of::<Pixel>();

/// An argument that makes no sense: an empty image, a number that is not finite, sizes that do not fit together.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InvalidArgument;

impl fmt::Display for InvalidArgument {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("invalid argument")
    }
}

impl std::error::Error for InvalidArgument {}

/// Borrowed pixels: BGRA, 8 bits per channel, premultiplied, top row first.
#[derive(Clone, Copy)]
pub struct Image<'a> {
    data: &'a [u8],
    width: usize,
    height: usize,
    stride: usize,
}

impl<'a> Image<'a> {
    pub fn new(data: &'a [u8], width: usize, height: usize, stride: usize) -> Result<Self, InvalidArgument> {
        let length = Self::byte_length(width, height, stride)?;
        let data = data.get(..length).ok_or(InvalidArgument)?;
        Ok(Self { data, width, height, stride })
    }

    /// Bytes from the first pixel to the last. The padding after the last row does not count: it may not exist.
    pub fn byte_length(width: usize, height: usize, stride: usize) -> Result<usize, InvalidArgument> {
        let side = 1..=MAX_SIDE;
        if !side.contains(&width) || !side.contains(&height) || stride < width * PIXEL_BYTES {
            return Err(InvalidArgument);
        }
        (height - 1)
            .checked_mul(stride)
            .and_then(|length| length.checked_add(width * PIXEL_BYTES))
            .filter(|&length| length <= isize::MAX as usize)
            .ok_or(InvalidArgument)
    }

    pub fn data(&self) -> &'a [u8] {
        self.data
    }

    pub fn width(&self) -> usize {
        self.width
    }

    pub fn height(&self) -> usize {
        self.height
    }

    /// Bytes from one row to the next.
    pub fn stride(&self) -> usize {
        self.stride
    }

    pub fn row(&self, y: usize) -> &'a [Pixel] {
        let start = y * self.stride;
        self.data[start..start + self.width * PIXEL_BYTES].as_chunks::<PIXEL_BYTES>().0
    }

    pub fn is_opaque(&self) -> bool {
        (0..self.height).all(|y| pixel::is_opaque(self.row(y)))
    }
}

impl fmt::Debug for Image<'_> {
    /// Without the pixels: what is on the screen does not belong in a log.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Image({} × {}, stride {})", self.width, self.height, self.stride)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_rows_through_the_stride() {
        let data: Vec<u8> = (0..28).collect();
        let image = Image::new(&data, 2, 3, 10).unwrap();
        assert_eq!(image.row(0), [[0, 1, 2, 3], [4, 5, 6, 7]]);
        assert_eq!(image.row(2), [[20, 21, 22, 23], [24, 25, 26, 27]]);
    }

    #[test]
    fn rejects_sizes_that_do_not_fit() {
        let data = [0; 64];
        assert!(Image::new(&data, 4, 4, 16).is_ok());
        assert!(Image::new(&data, 0, 4, 16).is_err());
        assert!(Image::new(&data, 4, 0, 16).is_err());
        assert!(Image::new(&data, 4, 4, 15).is_err());
        assert!(Image::new(&data, 4, 5, 16).is_err());
        assert!(Image::new(&data, usize::MAX, 1, usize::MAX).is_err());
        assert!(Image::new(&data, 1, 3, usize::MAX).is_err());
    }
}
