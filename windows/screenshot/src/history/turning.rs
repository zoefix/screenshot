//! What is left of a picture that somebody has turned, flipped and cropped.

use screenshot_model::{MarkArea, MarkFrame};
use screenshot_output::Shot;

/// A part of a canvas in whole pixels. The canvas is the picture after it was turned and then flipped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cut {
    /// Quarters clockwise, 0 to 3.
    turns: u32,
    is_flipped: bool,
    left: usize,
    top: usize,
    pub width: usize,
    pub height: usize,
}

impl Cut {
    /// Nothing for a frame that leaves the picture as it is. `size` is that of the picture in pixels.
    pub fn of(frame: &MarkFrame, size: (u32, u32), scale: f64) -> Option<Self> {
        let whole = MarkArea { x: 0.0, y: 0.0, width: frame.width, height: frame.height };
        if frame.turns == 0 && !frame.flipped && frame.crop == whole {
            return None;
        }
        let (width, height) = (size.0.max(1) as usize, size.1.max(1) as usize);
        let turns = frame.turns % 4;
        let (canvas_width, canvas_height) = if turns.is_multiple_of(2) { (width, height) } else { (height, width) };
        let pixels = |points: f64| (points * scale).round().max(0.0) as usize;
        let (left, top) = (pixels(frame.crop.x).min(canvas_width - 1), pixels(frame.crop.y).min(canvas_height - 1));
        Some(Self {
            turns,
            is_flipped: frame.flipped,
            left,
            top,
            width: pixels(frame.crop.width).clamp(1, canvas_width - left),
            height: pixels(frame.crop.height).clamp(1, canvas_height - top),
        })
    }

    /// The first part of a long picture, half as long again as it is wide. All of it would be nothing but a thin line among
    /// others.
    pub fn beginning((width, height): (u32, u32)) -> Self {
        let (width, height) = (width.max(1) as usize, height.max(1) as usize);
        let longest = (width.min(height) * 3 / 2).max(1);
        Self { turns: 0, is_flipped: false, left: 0, top: 0, width: width.min(longest), height: height.min(longest) }
    }

    /// Where the part begins on the canvas, in points.
    pub fn origin(&self, scale: f64) -> (f64, f64) {
        (self.left as f64 / scale, self.top as f64 / scale)
    }

    /// The part alone. Its own corners are gone then, at least some of them.
    pub fn apply(&self, shot: &Shot) -> Shot {
        let (width, height) = (shot.width as usize, shot.height as usize);
        let all = shot.pixels.as_chunks::<4>().0;
        let mut pixels = Vec::with_capacity(self.width * self.height * 4);
        for y in self.top..self.top + self.height {
            if self.turns == 0 && !self.is_flipped {
                let start = y * width + self.left;
                pixels.extend_from_slice(all[start..start + self.width].as_flattened());
                continue;
            }
            for x in self.left..self.left + self.width {
                let (column, row) = self.source(x, y, width, height);
                pixels.extend_from_slice(&all[row * width + column]);
            }
        }
        Shot { pixels, width: self.width as u32, height: self.height as u32, scale: shot.scale, is_shaped: false }
    }

    /// The pixel of the picture that ends up at a place on the canvas.
    fn source(&self, x: usize, y: usize, width: usize, height: usize) -> (usize, usize) {
        let canvas_width = if self.turns.is_multiple_of(2) { width } else { height };
        let x = if self.is_flipped { canvas_width - 1 - x } else { x };
        match self.turns {
            0 => (x, y),
            1 => (y, height - 1 - x),
            2 => (width - 1 - x, height - 1 - y),
            _ => (width - 1 - y, x),
        }
    }
}

#[cfg(test)]
mod tests {
    use screenshot_model::MarkDocument;

    use super::*;

    /// Three by two pixels, each of which knows its place.
    fn numbered() -> Shot {
        let pixels = (0..2_u8).flat_map(|y| (0..3_u8).flat_map(move |x| [y << 4 | x, 0, 0, 255])).collect();
        Shot { pixels, width: 3, height: 2, scale: 2.0, is_shaped: true }
    }

    fn rows(shot: &Shot) -> Vec<Vec<u8>> {
        let row = |row: &[u8]| row.iter().step_by(4).copied().collect();
        shot.pixels.chunks_exact(shot.width as usize * 4).map(row).collect()
    }

    /// What the editor leaves of the picture after these steps.
    fn edited(steps: impl FnOnce(&mut MarkDocument)) -> Option<Shot> {
        let mut document = MarkDocument::for_picture(1.5, 1.0);
        steps(&mut document);
        Some(Cut::of(&document.frame()?, (3, 2), 2.0)?.apply(&numbered()))
    }

    #[test]
    fn a_picture_that_nobody_has_touched_stays_as_it_is() {
        assert_eq!(edited(|_| {}), None);
        assert_eq!(edited(|document| (0..4).for_each(|_| document.rotate())), None);
    }

    #[test]
    fn turns_and_flips_in_the_order_of_the_model() {
        let turned = edited(MarkDocument::rotate).unwrap();
        assert_eq!(rows(&turned), [[0x10, 0x00], [0x11, 0x01], [0x12, 0x02]]);
        assert!(!turned.is_shaped && turned.scale == 2.0);
        let upside_down = edited(|document| (0..2).for_each(|_| document.rotate())).unwrap();
        assert_eq!(rows(&upside_down), [[0x12, 0x11, 0x10], [0x02, 0x01, 0x00]]);
        let to_the_left = edited(|document| (0..3).for_each(|_| document.rotate())).unwrap();
        assert_eq!(rows(&to_the_left), [[0x02, 0x12], [0x01, 0x11], [0x00, 0x10]]);
        assert_eq!(rows(&edited(MarkDocument::flip).unwrap()), [[0x02, 0x01, 0x00], [0x12, 0x11, 0x10]]);
        let both = edited(|document| {
            document.rotate();
            document.flip();
        });
        assert_eq!(rows(&both.unwrap()), [[0x00, 0x10], [0x01, 0x11], [0x02, 0x12]]);
    }

    #[test]
    fn leaves_only_what_was_cropped() {
        let area = MarkArea { x: 0.5, y: 0.0, width: 1.0, height: 0.5 };
        let cropped = edited(|document| document.crop(area)).unwrap();
        assert_eq!(rows(&cropped), [[0x01, 0x02]]);
        let mut document = MarkDocument::for_picture(1.5, 1.0);
        document.crop(area);
        assert_eq!(Cut::of(&document.frame().unwrap(), (3, 2), 2.0).unwrap().origin(2.0), (0.5, 0.0));
        // The file may have fewer pixels than somebody has written down.
        let small = Cut::of(&document.frame().unwrap(), (1, 1), 2.0).unwrap();
        assert_eq!((small.left, small.top, small.width, small.height), (0, 0, 1, 1));
    }

    #[test]
    fn a_long_picture_is_shown_by_its_beginning() {
        let size = |cut: Cut| (cut.width, cut.height);
        assert_eq!(size(Cut::beginning((800, 9000))), (800, 1200));
        assert_eq!(size(Cut::beginning((9000, 800))), (1200, 800));
        assert_eq!(size(Cut::beginning((800, 600))), (800, 600));
        assert_eq!(rows(&Cut::beginning((1, 2)).apply(&numbered())), [[0x00]]);
    }
}
