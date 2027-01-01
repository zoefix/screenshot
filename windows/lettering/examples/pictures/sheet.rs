//! Pixels to draw a made-up screen on: boxes, lines and rings with soft edges, and letters.

use screenshot_image::Pixel;
use screenshot_lettering::{Frame, Part};
use screenshot_reading::Picture;

/// Opaque pixels. All measures are in points, unless something else is said.
pub struct Sheet {
    size: Part,
    scale: f64,
    pub pixels: Vec<Pixel>,
}

fn channels(color: u32) -> [f64; 3] {
    let [_, red, green, blue] = color.to_be_bytes();
    [blue, green, red].map(f64::from)
}

/// A pixel, and whatever it lets through of the one below it. Both are premultiplied.
pub fn over(above: Pixel, below: Pixel) -> Pixel {
    let rest = u32::from(u8::MAX - above[3]);
    std::array::from_fn(|channel| (u32::from(above[channel]) + u32::from(below[channel]) * rest / 255).min(255) as u8)
}

impl Sheet {
    pub fn new((width, height): (f64, f64), scale: f64) -> Self {
        let size = Part::new(0, 0, (width * scale).round() as i32, (height * scale).round() as i32);
        Self { size, scale, pixels: vec![[0, 0, 0, u8::MAX]; (size.width() * size.height()) as usize] }
    }

    /// Everything, in pixels.
    pub fn whole(&self) -> Part {
        self.size
    }

    pub fn scale(&self) -> f64 {
        self.scale
    }

    pub fn picture(&self) -> Option<Picture> {
        let (width, height) = (self.size.width() as u32, self.size.height() as u32);
        Picture::new(width, height, self.scale, self.pixels.as_flattened().to_vec())
    }

    fn mix(&mut self, x: i32, y: i32, color: [f64; 3], share: f64) {
        let pixel = &mut self.pixels[(y * self.size.width() + x) as usize];
        for (channel, wanted) in pixel.iter_mut().zip(color) {
            let level = f64::from(*channel);
            *channel = (level + (wanted - level) * share).round() as u8;
        }
    }

    /// Colors everything inside of a shape. `distance` tells how far away from its edge a place is, in pixels, and is
    /// below zero inside of it.
    fn paint(&mut self, around: Frame, color: u32, alpha: f64, distance: impl Fn(f64, f64) -> f64) {
        let color = channels(color);
        let part = Part::around(around.scaled(self.scale).grown(1.0, 1.0), self.size);
        for y in part.top..part.bottom {
            for x in part.left..part.right {
                let share = (0.5 - distance(f64::from(x) + 0.5, f64::from(y) + 0.5)).clamp(0.0, 1.0) * alpha;
                if share > 0.0 {
                    self.mix(x, y, color, share);
                }
            }
        }
    }

    pub fn fill(&mut self, area: Frame, color: u32, radius: f64, alpha: f64) {
        let corner = rounded(area.scaled(self.scale), radius * self.scale);
        self.paint(area, color, alpha, corner);
    }

    /// A line along the inside of an edge.
    pub fn stroke(&mut self, area: Frame, color: u32, radius: f64, width: f64) {
        let (edge, width) = (rounded(area.scaled(self.scale), radius * self.scale), width * self.scale);
        self.paint(area, color, 1.0, |x, y| {
            let distance = edge(x, y);
            distance.max(-distance - width)
        });
    }

    /// With round ends.
    pub fn line(&mut self, from: (f64, f64), to: (f64, f64), width: f64, color: u32) {
        let scale = self.scale;
        let [(ax, ay), (bx, by)] = [from, to].map(|(x, y)| (x * scale, y * scale));
        let (across, down) = (bx - ax, by - ay);
        let length = (across * across + down * down).max(1e-9);
        let around =
            Frame { left: from.0.min(to.0), top: from.1.min(to.1), right: from.0.max(to.0), bottom: from.1.max(to.1) };
        self.paint(around.grown(width, width), color, 1.0, |x, y| {
            let along = (((x - ax) * across + (y - ay) * down) / length).clamp(0.0, 1.0);
            (x - ax - along * across).hypot(y - ay - along * down) - width * scale / 2.0
        });
    }

    /// Without a width it is a whole disc.
    pub fn ring(&mut self, (x, y): (f64, f64), radius: f64, width: Option<f64>, color: u32) {
        let (center, scale) = ((x * self.scale, y * self.scale), self.scale);
        let around = Frame::new(x, y, 0.0, 0.0).grown(radius, radius);
        self.paint(around, color, 1.0, |x, y| {
            let distance = (x - center.0).hypot(y - center.1) - radius * scale;
            width.map_or(distance, |width| distance.max(-distance - width * scale))
        });
    }

    /// From the upper left corner to the lower right one.
    pub fn gradient(&mut self, area: Frame, colors: &[u32]) {
        let (frame, part) = (area.scaled(self.scale), Part::around(area.scaled(self.scale), self.size));
        let length = frame.width() * frame.width() + frame.height() * frame.height();
        let colors: Vec<[f64; 3]> = colors.iter().copied().map(channels).collect();
        for y in part.top..part.bottom {
            for x in part.left..part.right {
                let (across, down) = (f64::from(x) + 0.5 - frame.left, f64::from(y) + 0.5 - frame.top);
                let place = (across * frame.width() + down * frame.height()) / length * (colors.len() - 1) as f64;
                let first = (place as usize).min(colors.len() - 2);
                let share = place - first as f64;
                self.mix(x, y, colors[first], 1.0);
                self.mix(x, y, colors[first + 1], share);
            }
        }
    }

    /// Places here and there that are a little lighter or darker, always the same ones, as in a photo.
    pub fn grain(&mut self, count: usize) {
        let mut state = 7_u32;
        let mut random = |limit: i32| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            ((state >> 8) % limit as u32) as i32
        };
        let (width, height, side) = (self.size.width(), self.size.height(), self.scale.round() as i32);
        for index in 0..count {
            let color = channels(if index < count / 2 { 0xFF_FFFF } else { 0 });
            let (left, top) = (random(width), random(height));
            for (x, y) in (0..side).flat_map(|y| (0..side).map(move |x| (left + x, top + y))) {
                if x < width && y < height {
                    self.mix(x, y, color, 0.05);
                }
            }
        }
    }

    /// Puts letters on it. `place` is where they belong, in pixels, and lies within the sheet.
    pub fn lay(&mut self, letters: &[Pixel], place: Part) {
        let width = self.size.width() as usize;
        for (y, letters) in (place.top..place.bottom).zip(letters.chunks_exact(place.width() as usize)) {
            let start = y as usize * width + place.left as usize;
            for (pixel, letter) in self.pixels[start..].iter_mut().zip(letters) {
                *pixel = over(*letter, *pixel);
            }
        }
    }
}

/// How far a place is away from a box with round corners. Everything is in pixels.
fn rounded(area: Frame, radius: f64) -> impl Fn(f64, f64) -> f64 {
    let (x, y) = (area.middle_x(), area.middle_y());
    let (across, down) = (area.width() / 2.0, area.height() / 2.0);
    let radius = radius.min(across).min(down);
    move |place_x, place_y| {
        let (right, below) = ((place_x - x).abs() - across + radius, (place_y - y).abs() - down + radius);
        right.max(0.0).hypot(below.max(0.0)) + right.max(below).min(0.0) - radius
    }
}
