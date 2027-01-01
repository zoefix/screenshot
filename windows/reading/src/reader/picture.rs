//! What is to be read.

use std::fmt;

use super::limits;

/// BGRA, the first row first, without gaps between the rows. Nobody looks at the last of the four bytes.
#[derive(Clone, PartialEq)]
pub struct Picture {
    pixels: Vec<u8>,
    width: u32,
    height: u32,
    scale: f64,
}

impl fmt::Debug for Picture {
    /// Without the pixels: what is on the screen does not belong in a log.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Picture({} x {})", self.width, self.height)
    }
}

impl Picture {
    /// `scale` is how many pixels make a point. Nothing when there are more or fewer pixels than the size says, or too
    /// many of them.
    pub fn new(width: u32, height: u32, scale: f64, pixels: Vec<u8>) -> Option<Self> {
        let fits = limits::length(width, height)? == pixels.len() && limits::SCALES.contains(&scale);
        fits.then_some(Self { pixels, width, height, scale })
    }

    /// White takes the place of whatever can be seen through it, such as the corners of a window. Its colors have to be
    /// premultiplied.
    pub fn on_white(mut self) -> Self {
        for pixel in self.pixels.as_chunks_mut::<4>().0 {
            let rest = u8::MAX - pixel[3];
            *pixel = pixel.map(|channel| channel.saturating_add(rest));
        }
        self
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    /// Pixels per point.
    pub fn scale(&self) -> f64 {
        self.scale
    }

    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    pub fn into_pixels(self) -> Vec<u8> {
        self.pixels
    }

    /// How many pixels there are.
    pub(super) fn content(&self) -> u64 {
        u64::from(self.width) * u64::from(self.height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_as_many_pixels_as_its_size_says() {
        assert!(Picture::new(3, 2, 1.0, vec![0; 24]).is_some());
        assert!(Picture::new(3, 2, 1.0, vec![0; 23]).is_none());
        assert!(Picture::new(0, 2, 1.0, Vec::new()).is_none());
        assert!(Picture::new(1, 1, f64::NAN, vec![0; 4]).is_none());
    }

    #[test]
    fn lies_on_white() {
        let picture = Picture::new(2, 1, 1.0, vec![0, 0, 0, 0, 10, 20, 30, 255]).unwrap().on_white();
        assert_eq!(picture.pixels(), [255, 255, 255, 255, 10, 20, 30, 255]);
    }
}
