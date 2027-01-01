//! Pixels in memory.

use std::alloc::{self, Layout};
use std::fmt;

use screenshot_image::{Image, InvalidArgument};

use crate::limits;

/// BGRA, premultiplied, the first row first, without gaps between the rows.
#[derive(Clone, PartialEq, Eq)]
pub struct Picture {
    pixels: Vec<u8>,
    width: u32,
    height: u32,
}

impl fmt::Debug for Picture {
    /// Without the pixels: what is on the screen does not belong in a log.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Picture({} x {})", self.width, self.height)
    }
}

/// So many zeros, or nothing when there is not enough memory. That is no reason to end the program.
pub fn zeros(length: usize) -> Option<Vec<u8>> {
    let layout = Layout::array::<u8>(length).ok().filter(|layout| layout.size() > 0)?;
    // SAFETY: The size is not zero, and the vector takes over what was allocated with just this layout.
    unsafe {
        let start = alloc::alloc_zeroed(layout);
        (!start.is_null()).then(|| Vec::from_raw_parts(start, length, length))
    }
}

impl Picture {
    /// Nothing when there are more or fewer pixels than the size says, or too many of them.
    pub fn new(width: u32, height: u32, pixels: Vec<u8>) -> Option<Self> {
        (limits::length(width, height)? == pixels.len()).then_some(Self { pixels, width, height })
    }

    /// One on which nothing can be seen yet.
    pub fn empty(width: u32, height: u32) -> Option<Self> {
        Some(Self { pixels: zeros(limits::length(width, height)?)?, width, height })
    }

    /// Whether there can be one of this size at all.
    pub fn is_possible(width: u32, height: u32) -> bool {
        limits::length(width, height).is_some()
    }

    pub fn width(&self) -> u32 {
        self.width
    }

    pub fn height(&self) -> u32 {
        self.height
    }

    pub fn pixels(&self) -> &[u8] {
        &self.pixels
    }

    pub fn pixels_mut(&mut self) -> &mut [u8] {
        &mut self.pixels
    }

    pub fn is_opaque(&self) -> bool {
        self.pixels.as_chunks::<4>().0.iter().all(|pixel| pixel[3] == u8::MAX)
    }

    pub fn image(&self) -> Result<Image<'_>, InvalidArgument> {
        let width = self.width as usize;
        Image::new(&self.pixels, width, self.height as usize, width * 4)
    }

    /// White takes the place of whatever can be seen through it.
    pub fn lay_on_white(&mut self) {
        for pixel in self.pixels.as_chunks_mut::<4>().0 {
            let rest = u8::MAX - pixel[3];
            *pixel = pixel.map(|channel| channel.saturating_add(rest));
        }
    }

    /// Lets more of what is behind it through, from 1 for no change to 0 for nothing left.
    pub fn fade(&mut self, opacity: f64) {
        let strength = (opacity * 255.0).round() as u32;
        self.pixels.iter_mut().for_each(|channel| *channel = ((u32::from(*channel) * strength + 127) / 255) as u8);
    }

    /// Turned and mirrored the way that a camera has noted. The numbers are those of EXIF: 1 is upright already, and
    /// from 5 on rows and columns change places.
    pub fn upright(self, orientation: u16) -> Self {
        let is_on_its_side = (5..=8).contains(&orientation);
        let (from_right, from_bottom) = (matches!(orientation, 2 | 3 | 7 | 8), matches!(orientation, 3 | 4 | 6 | 7));
        if !is_on_its_side && !from_right && !from_bottom {
            return self;
        }
        let (width, height) = (self.width as usize, self.height as usize);
        let (columns, rows) = if is_on_its_side { (height, width) } else { (width, height) };
        let old = self.pixels.as_chunks::<4>().0;
        let mut pixels = Vec::with_capacity(self.pixels.len());
        for y in 0..rows {
            for x in 0..columns {
                let (column, row) = if is_on_its_side { (y, x) } else { (x, y) };
                let column = if from_right { width - 1 - column } else { column };
                let row = if from_bottom { height - 1 - row } else { row };
                pixels.extend_from_slice(&old[row * width + column]);
            }
        }
        Self { pixels, width: columns as u32, height: rows as u32 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Three by two pixels, each of which knows its place.
    fn numbered() -> Picture {
        let pixels = (0..2_u8).flat_map(|y| (0..3_u8).flat_map(move |x| [y << 4 | x, 0, 0, 255])).collect();
        Picture::new(3, 2, pixels).unwrap()
    }

    fn rows(picture: &Picture) -> Vec<Vec<u8>> {
        let row = |row: &[u8]| row.iter().step_by(4).copied().collect();
        picture.pixels.chunks_exact(picture.width as usize * 4).map(row).collect()
    }

    #[test]
    fn has_as_many_pixels_as_it_says() {
        assert!(Picture::new(3, 2, vec![0; 23]).is_none() && Picture::new(3, 2, vec![0; 25]).is_none());
        assert!(Picture::new(0, 2, Vec::new()).is_none() && !Picture::is_possible(200_000, 2));
        assert_eq!(Picture::empty(3, 2), Picture::new(3, 2, vec![0; 24]));
        assert!(numbered().is_opaque() && !Picture::empty(3, 2).unwrap().is_opaque());
        assert_eq!(format!("{:?}", numbered()), "Picture(3 x 2)");
        assert_eq!(numbered().image().unwrap().row(1)[2], [0x12, 0, 0, 255]);
    }

    #[test]
    fn turns_every_way_that_a_camera_can_be_held() {
        for (orientation, expected) in [
            (1, vec![vec![0x00, 0x01, 0x02], vec![0x10, 0x11, 0x12]]),
            (2, vec![vec![0x02, 0x01, 0x00], vec![0x12, 0x11, 0x10]]),
            (3, vec![vec![0x12, 0x11, 0x10], vec![0x02, 0x01, 0x00]]),
            (4, vec![vec![0x10, 0x11, 0x12], vec![0x00, 0x01, 0x02]]),
            (5, vec![vec![0x00, 0x10], vec![0x01, 0x11], vec![0x02, 0x12]]),
            (6, vec![vec![0x10, 0x00], vec![0x11, 0x01], vec![0x12, 0x02]]),
            (7, vec![vec![0x12, 0x02], vec![0x11, 0x01], vec![0x10, 0x00]]),
            (8, vec![vec![0x02, 0x12], vec![0x01, 0x11], vec![0x00, 0x10]]),
            // No camera writes these.
            (0, vec![vec![0x00, 0x01, 0x02], vec![0x10, 0x11, 0x12]]),
            (9, vec![vec![0x00, 0x01, 0x02], vec![0x10, 0x11, 0x12]]),
        ] {
            let turned = numbered().upright(orientation);
            assert_eq!(rows(&turned), expected, "{orientation}");
            assert_eq!(turned.height as usize, expected.len(), "{orientation}");
        }
    }

    #[test]
    fn white_shines_through() {
        let mut picture = Picture::new(3, 1, vec![0, 0, 0, 0, 0, 0, 128, 128, 9, 8, 7, 255]).unwrap();
        picture.lay_on_white();
        assert_eq!(picture.pixels, [255, 255, 255, 255, 127, 127, 255, 255, 9, 8, 7, 255]);
    }

    #[test]
    fn fades_all_channels_alike() {
        let mut picture = Picture::new(2, 1, vec![255, 255, 255, 255, 0, 0, 100, 200]).unwrap();
        picture.fade(0.7);
        assert_eq!(picture.pixels, [179, 179, 179, 179, 0, 0, 70, 140]);
    }

    #[test]
    fn a_lack_of_memory_is_no_disaster() {
        assert_eq!(zeros(5), Some(vec![0; 5]));
        assert_eq!(zeros(0), None);
        assert_eq!(zeros(isize::MAX as usize), None);
    }
}
