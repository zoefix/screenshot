//! Pixels in memory: BGRA, premultiplied, without gaps between the rows.

use screenshot_image::{ImageMut, Rect, Redaction, redact};
use screenshot_model::MarkArea;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub width: usize,
    pub height: usize,
    pub pixels: Vec<u8>,
}

/// Which part of a document something shows, and how large.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct View {
    /// The point of the document in the top left corner.
    pub origin: (f64, f64),
    /// Pixels for each point.
    pub scale: f64,
}

/// Whole pixels of a picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Region {
    pub left: usize,
    pub top: usize,
    pub width: usize,
    pub height: usize,
}

impl Region {
    /// All pixels that an area touches in a picture of this size, or nothing when it lies outside.
    pub(crate) fn of(area: &MarkArea, view: &View, size: (usize, usize)) -> Option<Self> {
        // A hair more or less is only a matter of how numbers are stored.
        const HAIR: f64 = 0.001;
        let low = |at: f64, origin: f64| ((at - origin) * view.scale + HAIR).floor().max(0.0) as usize;
        let high = |at: f64, origin: f64, limit: usize| {
            (((at - origin) * view.scale - HAIR).ceil().max(0.0) as usize).min(limit)
        };
        let (left, top) = (low(area.x, view.origin.0), low(area.y, view.origin.1));
        let right = high(area.x + area.width, view.origin.0, size.0);
        let bottom = high(area.y + area.height, view.origin.1, size.1);
        (right > left && bottom > top).then(|| Self { left, top, width: right - left, height: bottom - top })
    }

    /// Where it is in the document.
    pub(crate) fn area(&self, view: &View) -> MarkArea {
        let along = |pixels: usize, origin: f64| origin + pixels as f64 / view.scale;
        MarkArea {
            x: along(self.left, view.origin.0),
            y: along(self.top, view.origin.1),
            width: self.width as f64 / view.scale,
            height: self.height as f64 / view.scale,
        }
    }

    /// The same for a picture that shows nothing else.
    pub fn view(&self, view: &View) -> View {
        let MarkArea { x, y, .. } = self.area(view);
        View { origin: (x, y), scale: view.scale }
    }

    pub(crate) fn shared_with(&self, other: &Self) -> Option<Self> {
        let (left, top) = (self.left.max(other.left), self.top.max(other.top));
        let right = (self.left + self.width).min(other.left + other.width);
        let bottom = (self.top + self.height).min(other.top + other.height);
        (right > left && bottom > top).then(|| Self { left, top, width: right - left, height: bottom - top })
    }

    /// The smallest one around both.
    pub(crate) fn with(&self, other: &Self) -> Self {
        let (left, top) = (self.left.min(other.left), self.top.min(other.top));
        let right = (self.left + self.width).max(other.left + other.width);
        let bottom = (self.top + self.height).max(other.top + other.height);
        Self { left, top, width: right - left, height: bottom - top }
    }
}

impl Picture {
    pub fn new(width: usize, height: usize, pixels: Vec<u8>) -> Option<Self> {
        (width > 0 && height > 0 && pixels.len() == width * height * 4).then_some(Self { width, height, pixels })
    }

    pub(crate) fn region(&self, area: &MarkArea, view: &View) -> Option<Region> {
        Region::of(area, view, (self.width, self.height))
    }

    /// Everything.
    pub(crate) fn whole(&self) -> Region {
        Region { left: 0, top: 0, width: self.width, height: self.height }
    }

    /// Copies what two pictures have in common from the other one. Both regions are those of the same larger picture.
    pub(crate) fn take_over(&mut self, own: &Region, other: &Self, place: &Region) {
        let Some(shared) = own.shared_with(place) else { return };
        for row in shared.top..shared.top + shared.height {
            let at = |region: &Region| ((row - region.top) * region.width + shared.left - region.left) * 4;
            let (to, from) = (at(own), at(place));
            self.pixels[to..to + shared.width * 4].copy_from_slice(&other.pixels[from..from + shared.width * 4]);
        }
    }

    /// The region has to lie within the picture.
    pub fn part(&self, region: Region) -> Self {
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
