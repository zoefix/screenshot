//! Positions and areas in the pixels of one monitor.

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Size {
    pub width: i32,
    pub height: i32,
}

/// The pixels from the left and top edge up to, but not including, the right and bottom one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Area {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Point {
    pub fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    pub fn moved(self, dx: i32, dy: i32) -> Self {
        Self { x: self.x + dx, y: self.y + dy }
    }

    /// The nearest position within an area, its right and bottom edge included.
    pub fn within(self, area: Area) -> Self {
        Self { x: self.x.clamp(area.left, area.right), y: self.y.clamp(area.top, area.bottom) }
    }
}

impl Area {
    pub fn new(origin: Point, size: Size) -> Self {
        Self { left: origin.x, top: origin.y, right: origin.x + size.width, bottom: origin.y + size.height }
    }

    /// The area with two opposite corners, whichever two of them they are.
    pub fn between(a: Point, b: Point) -> Self {
        Self { left: a.x.min(b.x), top: a.y.min(b.y), right: a.x.max(b.x), bottom: a.y.max(b.y) }
    }

    pub fn origin(self) -> Point {
        Point { x: self.left, y: self.top }
    }

    pub fn width(self) -> i32 {
        self.right - self.left
    }

    pub fn height(self) -> i32 {
        self.bottom - self.top
    }

    pub fn size(self) -> Size {
        Size { width: self.width(), height: self.height() }
    }

    pub fn middle(self) -> Point {
        Point { x: self.left + self.width() / 2, y: self.top + self.height() / 2 }
    }

    pub fn is_empty(self) -> bool {
        self.right <= self.left || self.bottom <= self.top
    }

    pub fn contains(self, point: Point) -> bool {
        (self.left..self.right).contains(&point.x) && (self.top..self.bottom).contains(&point.y)
    }

    /// Larger by a distance on every side, or smaller when it is negative.
    pub fn grown(self, by: i32) -> Self {
        Self { left: self.left - by, top: self.top - by, right: self.right + by, bottom: self.bottom + by }
    }

    pub fn moved(self, dx: i32, dy: i32) -> Self {
        Self { left: self.left + dx, top: self.top + dy, right: self.right + dx, bottom: self.bottom + dy }
    }

    /// What both have in common, or nothing.
    pub fn shared_with(self, other: Self) -> Option<Self> {
        let shared = Self {
            left: self.left.max(other.left),
            top: self.top.max(other.top),
            right: self.right.min(other.right),
            bottom: self.bottom.min(other.bottom),
        };
        (!shared.is_empty()).then_some(shared)
    }

    /// What is left of it around a hole: above, below, to the left and to the right of it.
    pub fn around(self, hole: Self) -> [Self; 4] {
        [
            Self { bottom: hole.top, ..self },
            Self { top: hole.bottom, ..self },
            Self { top: hole.top, bottom: hole.bottom, right: hole.left, ..self },
            Self { top: hole.top, bottom: hole.bottom, left: hole.right, ..self },
        ]
    }

    /// The same size, as far inside the bounds as possible.
    pub fn kept_within(self, bounds: Self) -> Self {
        let dx = (bounds.right - self.right).min(0).max(bounds.left - self.left);
        let dy = (bounds.bottom - self.bottom).min(0).max(bounds.top - self.top);
        self.moved(dx, dy)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MONITOR: Area = Area { left: 0, top: 0, right: 1920, bottom: 1080 };

    #[test]
    fn any_two_corners_make_the_same_area() {
        let area = Area { left: 10, top: 20, right: 110, bottom: 70 };
        for (a, b) in [((10, 20), (110, 70)), ((110, 70), (10, 20)), ((10, 70), (110, 20)), ((110, 20), (10, 70))] {
            assert_eq!(Area::between(Point::new(a.0, a.1), Point::new(b.0, b.1)), area);
        }
        assert_eq!(area.size(), Size { width: 100, height: 50 });
        assert_eq!(area.middle(), Point::new(60, 45));
        assert!(area.contains(Point::new(10, 20)) && !area.contains(Point::new(110, 70)));
    }

    #[test]
    fn stays_within_the_monitor() {
        let area = Area::new(Point::new(1900, -30), Size { width: 100, height: 50 });
        assert_eq!(area.kept_within(MONITOR), Area { left: 1820, top: 0, right: 1920, bottom: 50 });
        // One that is too large begins where the monitor does.
        let large = Area::new(Point::new(5, 5), Size { width: 3000, height: 100 });
        assert_eq!(large.kept_within(MONITOR).left, 0);
        assert_eq!(Point::new(-5, 2000).within(MONITOR), Point::new(0, 1080));
    }

    #[test]
    fn what_is_around_a_hole_leaves_nothing_out() {
        let hole = Area { left: 100, top: 200, right: 700, bottom: 500 };
        let parts = MONITOR.around(hole);
        let pixels = |area: Area| area.width() * area.height();
        assert_eq!(parts.into_iter().map(pixels).sum::<i32>(), pixels(MONITOR) - pixels(hole));
        assert!(parts.iter().all(|part| part.shared_with(hole).is_none()));
        assert_eq!(parts[3], Area { left: 700, top: 200, right: 1920, bottom: 500 });
        // Nothing is around something that is just as large.
        assert!(MONITOR.around(MONITOR).into_iter().all(Area::is_empty));
    }

    #[test]
    fn areas_share_what_lies_in_both() {
        let window = Area { left: -200, top: 900, right: 300, bottom: 1300 };
        assert_eq!(window.shared_with(MONITOR), Some(Area { left: 0, top: 900, right: 300, bottom: 1080 }));
        assert_eq!(window.shared_with(Area { left: 300, top: 0, right: 400, bottom: 1000 }), None);
    }
}
