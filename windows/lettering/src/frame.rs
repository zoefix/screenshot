//! Boxes: in points while texts are set, and in whole pixels wherever somebody looks at pixels.

use screenshot_image::Rect;
use screenshot_reading::Area;

/// A box on a picture, counted from its top left corner. In points, unless something else is said.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Frame {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

/// Whole pixels. The right and the lower edge are the first ones that are no part of it. Without any pixel all of this
/// is zero.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Part {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Frame {
    pub fn new(left: f64, top: f64, width: f64, height: f64) -> Self {
        Self { left, top, right: left + width, bottom: top + height }
    }

    pub fn width(&self) -> f64 {
        self.right - self.left
    }

    pub fn height(&self) -> f64 {
        self.bottom - self.top
    }

    pub fn middle_x(&self) -> f64 {
        (self.left + self.right) / 2.0
    }

    pub fn middle_y(&self) -> f64 {
        (self.top + self.bottom) / 2.0
    }

    /// The smallest one that has both in it.
    pub fn joined(self, other: Self) -> Self {
        Self {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }

    /// The smallest one that has all of them in it.
    pub fn around(frames: impl IntoIterator<Item = Self>) -> Option<Self> {
        frames.into_iter().reduce(Self::joined)
    }

    /// What both have in common, if that is anything.
    pub fn shared_with(self, other: Self) -> Option<Self> {
        let shared = Self {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        };
        (shared.right > shared.left && shared.bottom > shared.top).then_some(shared)
    }

    pub fn contains(self, other: Self) -> bool {
        self.left <= other.left && self.top <= other.top && self.right >= other.right && self.bottom >= other.bottom
    }

    /// Larger by the first length on the left and on the right, and by the second one above and below.
    pub fn grown(self, across: f64, down: f64) -> Self {
        Self { left: self.left - across, top: self.top - down, right: self.right + across, bottom: self.bottom + down }
    }

    pub fn moved(self, across: f64, down: f64) -> Self {
        Self { left: self.left + across, top: self.top + down, right: self.right + across, bottom: self.bottom + down }
    }

    /// From points to pixels, or back.
    pub fn scaled(self, by: f64) -> Self {
        Self { left: self.left * by, top: self.top * by, right: self.right * by, bottom: self.bottom * by }
    }
}

impl Part {
    pub fn new(left: i32, top: i32, width: i32, height: i32) -> Self {
        Self { left, top, right: left + width, bottom: top + height }.sound()
    }

    /// All pixels that a box touches, as far as they are inside of `bounds`. The box is in pixels.
    pub fn around(frame: Frame, bounds: Self) -> Self {
        // A number that is none fails this as well.
        let is_there = frame.right > frame.left && frame.bottom > frame.top;
        if !is_there {
            return Self::default();
        }
        // Nothing beyond the bounds has to fit into a whole number.
        let low = |place: f64, from: i32, to: i32| place.clamp(f64::from(from), f64::from(to)).floor() as i32;
        let high = |place: f64, from: i32, to: i32| place.clamp(f64::from(from), f64::from(to)).ceil() as i32;
        Self {
            left: low(frame.left, bounds.left, bounds.right),
            top: low(frame.top, bounds.top, bounds.bottom),
            right: high(frame.right, bounds.left, bounds.right),
            bottom: high(frame.bottom, bounds.top, bounds.bottom),
        }
        .sound()
    }

    pub fn width(&self) -> i32 {
        self.right - self.left
    }

    pub fn height(&self) -> i32 {
        self.bottom - self.top
    }

    pub fn is_empty(&self) -> bool {
        self.right <= self.left || self.bottom <= self.top
    }

    /// The smallest one that has both in it.
    pub fn joined(self, other: Self) -> Self {
        if self.is_empty() {
            return other;
        }
        if other.is_empty() {
            return self;
        }
        Self {
            left: self.left.min(other.left),
            top: self.top.min(other.top),
            right: self.right.max(other.right),
            bottom: self.bottom.max(other.bottom),
        }
    }

    /// What both have in common.
    pub fn shared_with(self, other: Self) -> Self {
        Self {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        }
        .sound()
    }

    /// Larger on every side.
    pub fn grown(self, by: i32) -> Self {
        Self { left: self.left - by, top: self.top - by, right: self.right + by, bottom: self.bottom + by }.sound()
    }

    pub fn moved(self, across: i32, down: i32) -> Self {
        Self { left: self.left + across, top: self.top + down, right: self.right + across, bottom: self.bottom + down }
            .sound()
    }

    fn sound(self) -> Self {
        if self.is_empty() { Self::default() } else { self }
    }
}

impl From<Area> for Frame {
    fn from(area: Area) -> Self {
        Self::new(area.x.into(), area.y.into(), area.width.into(), area.height.into())
    }
}

impl From<Part> for Frame {
    fn from(part: Part) -> Self {
        Self { left: part.left.into(), top: part.top.into(), right: part.right.into(), bottom: part.bottom.into() }
    }
}

impl From<Part> for Area {
    fn from(part: Part) -> Self {
        Self { x: part.left as f32, y: part.top as f32, width: part.width() as f32, height: part.height() as f32 }
    }
}

impl From<Part> for Rect {
    fn from(part: Part) -> Self {
        Self { x: part.left, y: part.top, width: part.width(), height: part.height() }
    }
}

impl From<Rect> for Part {
    fn from(rect: Rect) -> Self {
        Self::new(rect.x, rect.y, rect.width, rect.height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_lie_around_and_within_each_other() {
        let (one, other) = (Frame::new(10.0, 20.0, 30.0, 10.0), Frame::new(30.0, 0.0, 100.0, 25.0));
        assert_eq!(one.joined(other), Frame::new(10.0, 0.0, 120.0, 30.0));
        assert_eq!(one.shared_with(other), Some(Frame::new(30.0, 20.0, 10.0, 5.0)));
        assert_eq!(one.shared_with(other.moved(10.0, 0.0)), None);
        assert!(one.grown(1.0, 0.0).contains(one) && !one.contains(one.moved(0.0, 1.0)));
        assert_eq!((one.middle_x(), one.middle_y()), (25.0, 25.0));
        assert_eq!(Frame::around([]), None);
    }

    #[test]
    fn a_part_has_every_pixel_that_is_touched() {
        let bounds = Part::new(0, 0, 100, 50);
        assert_eq!(Part::around(Frame::new(1.2, 1.8, 2.0, 2.0), bounds), Part::new(1, 1, 3, 3));
        assert_eq!(Part::around(Frame::new(-10.0, 40.0, 1e12, 1e12), bounds), Part::new(0, 40, 100, 10));
        for nothing in [
            Frame::new(200.0, 0.0, 5.0, 5.0),
            Frame::new(5.0, 5.0, 0.0, 5.0),
            Frame::new(f64::NAN, 5.0, 5.0, 5.0),
            Frame::new(5.0, 5.0, 5.0, f64::NAN),
        ] {
            assert_eq!(Part::around(nothing, bounds), Part::default(), "{nothing:?}");
        }
    }

    #[test]
    fn nothing_is_lost_or_gained_by_nothing() {
        let part = Part::new(5, 6, 7, 8);
        assert_eq!(part.joined(Part::default()), part);
        assert_eq!(Part::default().joined(part), part);
        assert_eq!(part.shared_with(part.moved(7, 0)), Part::default());
        assert!(part.grown(-4).is_empty() && Part::new(3, 3, -1, 5).is_empty());
        assert_eq!(Part::from(Rect::from(part)), part);
    }
}
