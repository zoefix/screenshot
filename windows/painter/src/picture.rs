//! Pixels in memory: BGRA, premultiplied, without gaps between the rows.

use screenshot_image::{ImageMut, Rect, Redaction, redact};
use screenshot_model::MarkArea;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>,
}

/// Whole pixels of a picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Region {
    pub left: usize,
    pub top: usize,
    pub width: usize,
    pub height: usize,
}

impl Picture {
    pub fn new(width: usize, height: usize, pixels: Vec<u8>) -> Option<Self> {
        (width > 0 && height > 0 && pixels.len() == width * height * 4).then_some(Self { width, height, pixels })
    }

    /// All pixels that an area touches, or nothing when it lies outside.
    pub(crate) fn region(&self, area: MarkArea, origin: (f64, f64), scale: f64) -> Option<Region> {
        // A hair more or less is only a matter of how numbers are stored.
        const HAIR: f64 = 0.001;
        let low = |at: f64, origin: f64| ((at - origin) * scale + HAIR).floor().max(0.0) as usize;
        let high =
            |at: f64, origin: f64, limit: usize| (((at - origin) * scale - HAIR).ceil().max(0.0) as usize).min(limit);
        let (left, top) = (low(area.x, origin.0), low(area.y, origin.1));
        let right = high(area.x + area.width, origin.0, self.width);
        let bottom = high(area.y + area.height, origin.1, self.height);
        (right > left && bottom > top).then(|| Region { left, top, width: right - left, height: bottom - top })
    }

    pub(crate) fn part(&self, region: Region) -> Self {
        let mut pixels = Vec::with_capacity(region.width * region.height * 4);
        for row in self.pixels.chunks_exact(self.width * 4).skip(region.top).take(region.height) {
            pixels.extend_from_slice(&row[region.left * 4..(region.left + region.width) * 4]);
        }
        Self { width: region.width, height: region.height, pixels }
    }

    pub(crate) fn redact(&mut self, region: Region, how: Redaction) {
        let stride = self.width * 4;
        let area = Rect {
            x: region.left as i32,
            y: region.top as i32,
            width: region.width as i32,
            height: region.height as i32,
        };
        let result = ImageMut::new(&mut self.pixels, self.width, self.height, stride)
            .and_then(|mut image| redact(&mut image, area, &how));
        if result.is_err() {
            // Nothing may stay readable just because a number makes no sense.
            for row in self.pixels.chunks_exact_mut(stride).skip(region.top).take(region.height) {
                let row = &mut row[region.left * 4..(region.left + region.width) * 4];
                row.chunks_exact_mut(4).for_each(|pixel| pixel.copy_from_slice(&[0, 0, 0, 255]));
            }
        }
    }
}
