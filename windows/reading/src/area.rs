//! Places in a picture.

use serde::{Deserialize, Serialize};

/// In pixels, from the top left corner of the picture.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Area {
    /// The smallest one that has all points in it.
    pub fn around(points: impl IntoIterator<Item = (f32, f32)>) -> Option<Self> {
        let mut points = points.into_iter();
        let (x, y) = points.next()?;
        let first = (x, y, x, y);
        let (left, top, right, bottom) = points
            .fold(first, |(left, top, right, bottom), (x, y)| (left.min(x), top.min(y), right.max(x), bottom.max(y)));
        Some(Self { x: left, y: top, width: right - left, height: bottom - top })
    }

    pub fn right(self) -> f32 {
        self.x + self.width
    }

    pub fn bottom(self) -> f32 {
        self.y + self.height
    }

    /// How much it covers.
    pub fn content(self) -> f32 {
        self.width * self.height
    }

    pub fn contains(self, (x, y): (f32, f32)) -> bool {
        (self.x..self.right()).contains(&x) && (self.y..self.bottom()).contains(&y)
    }

    /// Larger by a distance on every side.
    pub fn grown(self, by: f32) -> Self {
        Self { x: self.x - by, y: self.y - by, width: self.width + 2.0 * by, height: self.height + 2.0 * by }
    }

    /// What both have in common, or nothing.
    pub fn shared_with(self, other: Self) -> Option<Self> {
        let (x, y) = (self.x.max(other.x), self.y.max(other.y));
        let (right, bottom) = (self.right().min(other.right()), self.bottom().min(other.bottom()));
        (right > x && bottom > y).then_some(Self { x, y, width: right - x, height: bottom - y })
    }

    /// How far a point is away from it. Nothing for those inside.
    pub fn distance(self, (x, y): (f32, f32)) -> f32 {
        let across = (self.x - x).max(x - self.right()).max(0.0);
        let down = (self.y - y).max(y - self.bottom()).max(0.0);
        across.hypot(down)
    }

    /// All pixels that it touches.
    pub fn whole(self) -> Self {
        let (x, y) = (self.x.floor(), self.y.floor());
        Self { x, y, width: self.right().ceil() - x, height: self.bottom().ceil() - y }
    }

    /// Whether it lies in a picture of this size, give or take a pixel. Nothing that is no number does.
    pub(crate) fn is_within(self, width: u32, height: u32) -> bool {
        let fits = |start: f32, length: f32, whole: u32| {
            start >= -1.0 && length >= 0.0 && start + length <= whole as f32 + 1.0
        };
        fits(self.x, self.width, width) && fits(self.y, self.height, height)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: Area = Area { x: 10.0, y: 20.0, width: 30.0, height: 10.0 };

    #[test]
    fn knows_what_is_inside() {
        assert!(AREA.contains((10.0, 20.0)) && !AREA.contains((40.0, 20.0)) && !AREA.contains((20.0, 30.0)));
        assert_eq!(AREA.distance((20.0, 25.0)), 0.0);
        assert_eq!(AREA.distance((43.0, 34.0)), 5.0);
        assert_eq!(Area::around([(40.0, 20.0), (10.0, 30.0), (12.0, 22.0)]), Some(AREA));
        assert_eq!(Area::around([]), None);
    }

    #[test]
    fn areas_share_what_lies_in_both() {
        let other = Area { x: 30.0, y: 0.0, width: 100.0, height: 25.0 };
        assert_eq!(AREA.shared_with(other), Some(Area { x: 30.0, y: 20.0, width: 10.0, height: 5.0 }));
        assert_eq!(AREA.shared_with(Area { x: 40.0, ..other }), None);
        let torn = Area { x: 1.2, y: 1.8, width: 2.0, height: 2.0 };
        assert_eq!(torn.whole(), Area { x: 1.0, y: 1.0, width: 3.0, height: 3.0 });
    }

    #[test]
    fn nothing_strange_is_in_a_picture() {
        assert!(AREA.is_within(40, 30) && !AREA.is_within(38, 30) && !AREA.is_within(40, 28));
        for strange in [f32::NAN, f32::INFINITY, -5.0] {
            assert!(!Area { x: strange, ..AREA }.is_within(100, 100), "{strange}");
            assert!(!Area { height: strange, ..AREA }.is_within(100, 100), "{strange}");
        }
    }
}
