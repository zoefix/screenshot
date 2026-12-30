//! The canvas of the editor: a picture that can be turned, flipped and cropped.

use kurbo::{Point, Rect, Size};
use serde::{Deserialize, Serialize};

use crate::geometry::{LIMIT, MarkArea, snap, snapped};

/// The shortest side of a canvas, in points: less than a pixel on any display.
const SHORTEST: f64 = 0.1;

/// How a canvas is made from a picture: first the picture is turned, then flipped, then cropped. In points. Marks are
/// in the coordinates of the whole canvas. Cropping only chooses a part of it, so it moves none of them.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MarkFrame {
    /// The size of the picture as it was.
    pub width: f64,
    pub height: f64,
    /// Quarters clockwise, 0 to 3.
    pub turns: u32,
    /// Whether left and right have changed places.
    pub flipped: bool,
    /// The part that is left, in the coordinates after turning and flipping.
    pub crop: MarkArea,
}

/// What can happen to a whole canvas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Motion {
    /// A quarter clockwise.
    TurnRight,
    /// A quarter the other way.
    TurnLeft,
    /// Left and right change places.
    Flip,
}

impl Motion {
    pub(crate) fn inverse(self) -> Self {
        match self {
            Self::TurnRight => Self::TurnLeft,
            Self::TurnLeft => Self::TurnRight,
            Self::Flip => Self::Flip,
        }
    }

    /// Where a point goes on a canvas of this size.
    pub(crate) fn moved(self, point: Point, canvas: Size) -> Point {
        let Point { x, y } = point;
        // Rounded first, or going there and back would not lead to the same point.
        let (width, height) = (snap(canvas.width), snap(canvas.height));
        snapped(match self {
            Self::TurnRight => Point::new(height - y, x),
            Self::TurnLeft => Point::new(y, width - x),
            Self::Flip => Point::new(width - x, y),
        })
    }
}

impl MarkFrame {
    /// The whole picture as it is.
    pub(crate) fn new(width: f64, height: f64) -> Self {
        let side = |length: f64| if length.is_nan() { SHORTEST } else { length.clamp(SHORTEST, LIMIT) };
        let (width, height) = (side(width), side(height));
        Self { width, height, turns: 0, flipped: false, crop: MarkArea { x: 0.0, y: 0.0, width, height } }
    }

    /// The same frame with numbers to rely on, if it makes any sense.
    pub(crate) fn checked(self) -> Option<Self> {
        let Self { width, height, turns, flipped, crop } = self;
        let frame = Self { turns, flipped, ..Self::new(width, height) };
        let crop = frame.common_part(crop).filter(|_| turns < 4)?;
        Some(Self { crop, ..frame })
    }

    /// The size of the whole canvas.
    pub(crate) fn canvas(&self) -> Size {
        if self.turns.is_multiple_of(2) {
            Size::new(self.width, self.height)
        } else {
            Size::new(self.height, self.width)
        }
    }

    /// Leaves only one part of the canvas, if that is large enough to be seen.
    pub(crate) fn cropped(&self, area: MarkArea) -> Option<Self> {
        let crop = self.common_part(area).filter(|crop| crop.width.min(crop.height) >= SHORTEST)?;
        Some(Self { crop, ..*self })
    }

    /// What an area has in common with the canvas, if anything.
    fn common_part(&self, area: MarkArea) -> Option<MarkArea> {
        let area = Rect::from(area);
        let part = area.abs().intersect(self.canvas().to_rect());
        (area.is_finite() && !part.is_zero_area()).then(|| MarkArea::exactly(part))
    }

    pub(crate) fn moved(&self, motion: Motion) -> Self {
        let Size { width: right, height: bottom } = self.canvas();
        let MarkArea { x, y, width, height } = self.crop;
        let crop = match motion {
            Motion::TurnRight => MarkArea { x: (bottom - y - height).max(0.0), y: x, width: height, height: width },
            Motion::TurnLeft => MarkArea { x: y, y: (right - x - width).max(0.0), width: height, height: width },
            Motion::Flip => MarkArea { x: (right - x - width).max(0.0), y, width, height },
        };
        // Behind a mirror, everything turns the other way.
        let quarters = match (motion, self.flipped) {
            (Motion::Flip, _) => 0,
            (Motion::TurnRight, false) | (Motion::TurnLeft, true) => 1,
            (Motion::TurnLeft, false) | (Motion::TurnRight, true) => 3,
        };
        Self { turns: (self.turns + quarters) % 4, flipped: self.flipped != (motion == Motion::Flip), crop, ..*self }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MOTIONS: [Motion; 3] = [Motion::TurnRight, Motion::TurnLeft, Motion::Flip];

    fn area(x: f64, y: f64, width: f64, height: f64) -> MarkArea {
        MarkArea { x, y, width, height }
    }

    /// Where a point of the picture is on the canvas, by the definition of the frame.
    fn place(frame: &MarkFrame, mut point: Point) -> Point {
        let mut size = Size::new(frame.width, frame.height);
        for _ in 0..frame.turns {
            point = Point::new(size.height - point.y, point.x);
            size = Size::new(size.height, size.width);
        }
        if frame.flipped { Point::new(size.width - point.x, point.y) } else { point }
    }

    #[test]
    fn every_order_of_movements_ends_at_the_right_frame() {
        let start = Point::new(30.0, 10.0);
        let (mut frame, mut point) = (MarkFrame::new(400.0, 250.0), start);
        for step in 0..60 {
            let motion = MOTIONS[(step * step + step / 7) % 3];
            point = motion.moved(point, frame.canvas());
            frame = frame.moved(motion);
            assert_eq!(point, place(&frame, start), "{frame:?} after step {step}");
            assert!(frame.turns < 4);
        }
    }

    #[test]
    fn every_movement_can_be_taken_back() {
        let frame = MarkFrame::new(333.25, 500.5).cropped(area(10.25, 20.5, 100.0, 300.0)).unwrap();
        let point = Point::new(12.34, 56.78);
        for motion in MOTIONS {
            let moved = frame.moved(motion);
            assert_ne!(moved, frame);
            assert_eq!(moved.moved(motion.inverse()), frame);
            let there = motion.moved(point, frame.canvas());
            assert_eq!(motion.inverse().moved(there, moved.canvas()), point);
        }
    }

    #[test]
    fn the_crop_moves_with_the_picture() {
        let frame = MarkFrame::new(400.0, 250.0).cropped(area(20.0, 30.0, 100.0, 50.0)).unwrap();
        assert_eq!(frame.moved(Motion::TurnRight).crop, area(170.0, 20.0, 50.0, 100.0));
        assert_eq!(frame.moved(Motion::TurnLeft).crop, area(30.0, 280.0, 50.0, 100.0));
        assert_eq!(frame.moved(Motion::Flip).crop, area(280.0, 30.0, 100.0, 50.0));
    }

    #[test]
    fn a_whole_picture_stays_whole() {
        // Not even close to hundredths, as with a picture of 96 pixels per inch.
        let (width, height) = (1001.0 / (96.0 / 72.0), 667.0 / (96.0 / 72.0));
        let frame = MarkFrame::new(width, height);
        assert_eq!((frame.width, frame.height, frame.crop), (width, height, area(0.0, 0.0, width, height)));
        assert_eq!(frame.moved(Motion::Flip).crop, frame.crop);
        assert_eq!(frame.moved(Motion::TurnRight).crop, area(0.0, 0.0, height, width));
        assert_eq!(frame.cropped(area(-5.0, -5.0, 9999.0, 9999.0)), Some(frame));
    }

    #[test]
    fn crops_only_to_what_is_there() {
        let frame = MarkFrame::new(400.0, 250.0);
        let crop = |x, y, width, height| frame.cropped(area(x, y, width, height)).map(|frame| frame.crop);
        assert_eq!(crop(-10.0, 200.0, 50.0, 100.0), Some(area(0.0, 200.0, 40.0, 50.0)));
        assert_eq!(crop(50.0, 60.0, -20.0, -30.0), Some(area(30.0, 30.0, 20.0, 30.0)));
        assert_eq!(crop(400.0, 0.0, 10.0, 10.0), None);
        assert_eq!(crop(10.0, 10.0, 0.0, 10.0), None);
        assert_eq!(crop(10.0, 10.0, 0.05, 10.0), None);
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(crop(bad, 0.0, 10.0, 10.0), None);
            assert_eq!(crop(0.0, 0.0, 10.0, bad), None);
        }
    }

    #[test]
    fn only_sensible_frames_pass() {
        let frame = MarkFrame::new(400.0, 250.0).moved(Motion::TurnRight);
        assert_eq!(frame.checked(), Some(frame));
        assert_eq!(MarkFrame { turns: 4, ..frame }.checked(), None);
        assert_eq!(MarkFrame { crop: area(900.0, 0.0, 10.0, 10.0), ..frame }.checked(), None);
        let absurd = MarkFrame { width: 1e300, height: -1.0, turns: 0, ..frame }.checked().unwrap();
        assert_eq!((absurd.width, absurd.height), (LIMIT, SHORTEST));
        // One digit is easily lost on the way to a file and back.
        let narrow = MarkFrame { crop: area(10.3, 0.0, SHORTEST - 1e-15, 10.0), ..frame };
        assert!(narrow.checked().is_some());
        assert_eq!(MarkFrame::new(f64::NAN, f64::INFINITY).canvas(), Size::new(SHORTEST, LIMIT));
    }
}
