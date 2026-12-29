//! Positions and boxes in points.

use kurbo::{Point, Rect, Vec2};
use serde::{Deserialize, Serialize};

/// How far from the origin something can be put: well beyond the largest image.
pub(crate) const LIMIT: f64 = 1_000_000.0;

/// A position in points. y grows down, and what the origin is, is the business of the caller.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct MarkPoint {
    pub x: f64,
    pub y: f64,
}

/// A box in points.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MarkArea {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl MarkPoint {
    /// The nearest position something can have, or nothing when a coordinate is not finite.
    pub(crate) fn checked(self) -> Option<Point> {
        let point = Point::from(self);
        point.is_finite().then(|| placed(point))
    }
}

impl MarkArea {
    /// A box down to its last digit.
    pub(crate) fn exactly(area: Rect) -> Self {
        Self { x: area.x0, y: area.y0, width: area.width(), height: area.height() }
    }
}

impl From<Point> for MarkPoint {
    fn from(point: Point) -> Self {
        Self { x: point.x, y: point.y }
    }
}

impl From<MarkPoint> for Point {
    fn from(point: MarkPoint) -> Self {
        Self::new(point.x, point.y)
    }
}

impl From<Rect> for MarkArea {
    /// Rounds once more, because sums of hundredths are not quite hundredths.
    fn from(area: Rect) -> Self {
        Self { x: snap(area.x0), y: snap(area.y0), width: snap(area.width()), height: snap(area.height()) }
    }
}

impl From<MarkArea> for Rect {
    fn from(area: MarkArea) -> Self {
        Self::new(area.x, area.y, area.x + area.width, area.y + area.height)
    }
}

/// Rounds to hundredths of a point, which is finer than any pixel. Marks consist of such numbers only. Because their
/// sums round to exactly the same hundredths wherever they come from, whatever is moved, turned or flipped and then put
/// back is what it was before.
pub(crate) fn snap(value: f64) -> f64 {
    // The last step turns a negative zero into an ordinary one.
    (value * 100.0).round() / 100.0 + 0.0
}

pub(crate) fn snapped(point: Point) -> Point {
    Point::new(snap(point.x), snap(point.y))
}

/// A coordinate that was saved. Turning a picture may have taken it beyond the limit, but not much farther.
pub(crate) fn restored(value: f64) -> f64 {
    snap(value.clamp(-4.0 * LIMIT, 4.0 * LIMIT))
}

/// The nearest position something can have.
pub(crate) fn placed(point: Point) -> Point {
    snapped(Point::new(point.x.clamp(-LIMIT, LIMIT), point.y.clamp(-LIMIT, LIMIT)))
}

/// The same for the corners of a box, whichever two of them they are.
pub(crate) fn placed_box(area: Rect) -> Rect {
    Rect::from_points(placed(area.origin()), placed(Point::new(area.x1, area.y1)))
}

/// As much of a movement as keeps a box where something can be.
pub(crate) fn within_limits(area: Rect, by: Vec2) -> Vec2 {
    // Turning a picture may have taken something a little further already.
    let along = |by: f64, low: f64, high: f64| by.clamp((-LIMIT - low).min(0.0), (LIMIT - high).max(0.0));
    Vec2::new(along(by.x, area.x0, area.x1), along(by.y, area.y0, area.y1))
}

/// A number from outside, rounded and within bounds. What is no number becomes the fallback.
pub(crate) fn bounded(value: f64, low: f64, high: f64, fallback: f64) -> f64 {
    if value.is_nan() { fallback } else { snap(value.clamp(low, high)) }
}

/// The smallest box around all points. Without any it is empty.
pub(crate) fn enclosing(points: impl IntoIterator<Item = Point>) -> Rect {
    let boxes = points.into_iter().map(|point| Rect::from_points(point, point));
    boxes.reduce(|all, one| all.union(one)).unwrap_or_default()
}

pub(crate) fn square(center: Point, side: f64) -> Rect {
    Rect::from_center_size(center, (side, side))
}

/// The same direction with a length of 1. A way that leads nowhere is taken as one to the right.
pub(crate) fn unit(way: Vec2) -> Vec2 {
    let length = way.hypot();
    if length > 1e-9 { way / length } else { Vec2::new(1.0, 0.0) }
}

/// A quarter turn to the left.
pub(crate) fn left_of(way: Vec2) -> Vec2 {
    Vec2::new(way.y, -way.x)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hundredths_survive_every_way_there_and_back() {
        for (step, from) in [(0.01, -3.0), (0.37, 812.0), (12.89, -99_000.0)] {
            for index in 0..500 {
                let value = snap(from + step * f64::from(index));
                for other in [0.01, 0.1, 33.33, 1439.99, 1_000_000.0] {
                    assert_eq!(snap(other - snap(other - value)), value);
                    assert_eq!(snap(snap(value + other) - other), value);
                }
            }
        }
        assert_eq!(snap(0.1 + 0.2), 0.3);
        assert!(snap(-0.001).is_sign_positive());
    }

    #[test]
    fn numbers_from_outside_are_finite_and_within_reach() {
        assert_eq!(MarkPoint { x: 1.234, y: -5.0 }.checked(), Some(Point::new(1.23, -5.0)));
        assert_eq!(MarkPoint { x: 1e300, y: -1e300 }.checked(), Some(Point::new(LIMIT, -LIMIT)));
        for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert_eq!(MarkPoint { x: bad, y: 0.0 }.checked(), None);
            assert_eq!(MarkPoint { x: 0.0, y: bad }.checked(), None);
        }
        assert_eq!((restored(-1_999_999.994), restored(1e300)), (-1_999_999.99, 4.0 * LIMIT));

        assert_eq!(bounded(f64::NAN, 1.0, 5.0, 3.0), 3.0);
        assert_eq!(bounded(f64::INFINITY, 1.0, 5.0, 3.0), 5.0);
        assert_eq!(bounded(-1e300, 1.0, 5.0, 3.0), 1.0);
        assert_eq!(bounded(2.345_678, 1.0, 5.0, 3.0), 2.35);
    }

    #[test]
    fn movements_end_at_the_limits() {
        let area = Rect::new(LIMIT - 30.0, -10.0, LIMIT - 10.0, 10.0);
        assert_eq!(within_limits(area, Vec2::new(5.0, -7.0)), Vec2::new(5.0, -7.0));
        assert_eq!(within_limits(area, Vec2::new(500.0, 2.0 * LIMIT)), Vec2::new(10.0, LIMIT - 10.0));
        let beyond = Rect::new(LIMIT + 5.0, 0.0, LIMIT + 6.0, 1.0);
        assert_eq!(within_limits(beyond, Vec2::new(1.0, 0.0)), Vec2::ZERO);
        assert_eq!(within_limits(beyond, Vec2::new(-1.0, 0.0)), Vec2::new(-1.0, 0.0));
    }

    #[test]
    fn encloses_points() {
        let points = [Point::new(3.0, -1.0), Point::new(-2.0, 4.0), Point::new(0.0, 0.0)];
        assert_eq!(enclosing(points), Rect::new(-2.0, -1.0, 3.0, 4.0));
        assert_eq!(enclosing([]), Rect::ZERO);
    }
}
