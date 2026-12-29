//! Boxes: how they are drawn, and what their handles do.

use kurbo::{Point, Rect, Vec2};

use crate::geometry::{placed, placed_box, snap};
use crate::selection::{MarkDirection, MarkHandle, MarkModifiers};

/// The shortest side of a box, in points.
pub(crate) const SHORTEST: f64 = 4.0;

/// Clockwise from the top left one.
pub(crate) const ALL: [MarkDirection; 8] = [
    MarkDirection::TopLeft,
    MarkDirection::Top,
    MarkDirection::TopRight,
    MarkDirection::Right,
    MarkDirection::BottomRight,
    MarkDirection::Bottom,
    MarkDirection::BottomLeft,
    MarkDirection::Left,
];

/// In the same order.
pub(crate) const CORNERS: [MarkDirection; 4] =
    [MarkDirection::TopLeft, MarkDirection::TopRight, MarkDirection::BottomRight, MarkDirection::BottomLeft];

pub(crate) fn handles(area: Rect, directions: &[MarkDirection]) -> Vec<MarkHandle> {
    let handle = |(index, &direction): (u32, &MarkDirection)| {
        let position = area.center() + way_to(area, direction);
        MarkHandle { index, position: position.into(), direction }
    };
    (0..).zip(directions).map(handle).collect()
}

/// From the middle of a box to one of its handles.
fn way_to(area: Rect, direction: MarkDirection) -> Vec2 {
    let (across, down) = match direction {
        MarkDirection::TopLeft => (-0.5, -0.5),
        MarkDirection::Top => (0.0, -0.5),
        MarkDirection::TopRight => (0.5, -0.5),
        MarkDirection::Right => (0.5, 0.0),
        MarkDirection::BottomRight => (0.5, 0.5),
        MarkDirection::Bottom => (0.0, 0.5),
        MarkDirection::BottomLeft => (-0.5, 0.5),
        MarkDirection::Left => (-0.5, 0.0),
        MarkDirection::Any => (0.0, 0.0),
    };
    Vec2::new(across * area.width(), down * area.height())
}

/// The box that is drawn from one point to another.
pub(crate) fn drawn(from: Point, to: Point, modifiers: MarkModifiers) -> Rect {
    let mut way = to - from;
    if modifiers.proportional {
        let side = way.x.abs().max(way.y.abs());
        way = Vec2::new(side.copysign(way.x), side.copysign(way.y));
    }
    let opposite = if modifiers.from_center { from - way } else { from };
    placed_box(Rect::from_points(opposite, from + way))
}

/// The box after one of its handles was pulled to a point. Pulled over the opposite side it comes out there.
pub(crate) fn resized(area: Rect, direction: MarkDirection, to: Point, modifiers: MarkModifiers) -> Rect {
    let way = way_to(area, direction);
    let handle = area.center() + way;
    let fixed = if modifiers.from_center { area.center() } else { area.center() - way };
    // How many times longer a side gets. Negative on the other side, and 1 if the handle does not belong to the side.
    let factor = |to: f64, handle: f64, fixed: f64| if handle == fixed { 1.0 } else { (to - fixed) / (handle - fixed) };
    let (mut across, mut down) = (factor(to.x, handle.x, fixed.x), factor(to.y, handle.y, fixed.y));
    if modifiers.proportional {
        let factor = match (way.x == 0.0, way.y == 0.0) {
            (true, _) => down.abs(),
            (_, true) => across.abs(),
            _ => across.abs().max(down.abs()),
        };
        (across, down) = (factor.copysign(across), factor.copysign(down));
    }
    let limited = |factor: f64, side: f64| factor.abs().max(SHORTEST / side.max(SHORTEST)).copysign(factor);
    (across, down) = (limited(across, area.width()), limited(down, area.height()));
    let moved = |x: f64, y: f64| Point::new(fixed.x + (x - fixed.x) * across, fixed.y + (y - fixed.y) * down);
    // At the limits there may be no room left for it.
    lengthened(placed_box(Rect::from_points(moved(area.x0, area.y0), moved(area.x1, area.y1))))
}

/// The same box, or a larger one if a side is too short.
pub(crate) fn lengthened(area: Rect) -> Rect {
    let Rect { x0, y0, x1, y1 } = area;
    Rect::new(x0, y0, x1.max(snap(x0 + SHORTEST)), y1.max(snap(y0 + SHORTEST)))
}

/// What becomes of something that keeps its proportions when a corner of its box is pulled to a point: how many times
/// larger it is then, and where its middle is. Pulled over the opposite corner it comes out there. `limit` turns a
/// factor into the nearest one that is allowed.
pub(crate) fn scaled(
    area: Rect,
    direction: MarkDirection,
    to: Point,
    from_center: bool,
    limit: impl Fn(f64) -> f64,
) -> (f64, Point) {
    let (center, way) = (area.center(), way_to(area, direction));
    let fixed = if from_center { center } else { center - way };
    let diagonal = center + way - fixed;
    let length = diagonal.hypot2();
    let wanted = if length > 0.0 { (to - fixed).dot(diagonal) / length } else { 1.0 };
    let factor = limit(wanted.abs());
    (factor, placed(fixed + (center - fixed) * factor.copysign(wanted)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::LIMIT;

    const FREE: MarkModifiers = MarkModifiers { proportional: false, from_center: false };
    const PROPORTIONAL: MarkModifiers = MarkModifiers { proportional: true, from_center: false };
    const FROM_CENTER: MarkModifiers = MarkModifiers { proportional: false, from_center: true };
    const BOTH: MarkModifiers = MarkModifiers { proportional: true, from_center: true };

    const AREA: Rect = Rect::new(100.0, 100.0, 300.0, 200.0);

    #[test]
    fn draws_in_every_direction() {
        let from = Point::new(50.0, 50.0);
        assert_eq!(drawn(from, Point::new(80.0, 60.0), FREE), Rect::new(50.0, 50.0, 80.0, 60.0));
        assert_eq!(drawn(from, Point::new(20.0, 10.0), FREE), Rect::new(20.0, 10.0, 50.0, 50.0));
        assert_eq!(drawn(from, Point::new(20.0, 60.0), PROPORTIONAL), Rect::new(20.0, 50.0, 50.0, 80.0));
        assert_eq!(drawn(from, Point::new(80.0, 60.0), FROM_CENTER), Rect::new(20.0, 40.0, 80.0, 60.0));
        assert_eq!(drawn(from, Point::new(60.0, 10.0), BOTH), Rect::new(10.0, 10.0, 90.0, 90.0));
    }

    #[test]
    fn has_a_handle_on_every_side() {
        let positions: Vec<Point> = handles(AREA, &ALL).iter().map(|handle| handle.position.into()).collect();
        let (left, right, top, bottom) = (100.0, 300.0, 100.0, 200.0);
        let expected = [
            (left, top),
            (200.0, top),
            (right, top),
            (right, 150.0),
            (right, bottom),
            (200.0, bottom),
            (left, bottom),
            (left, 150.0),
        ];
        assert_eq!(positions, expected.map(|(x, y)| Point::new(x, y)));
        let corners = handles(AREA, &CORNERS);
        assert_eq!(corners.iter().map(|handle| handle.index).collect::<Vec<u32>>(), [0, 1, 2, 3]);
        assert_eq!(corners[2].direction, MarkDirection::BottomRight);
        assert_eq!(Point::from(corners[2].position), Point::new(right, bottom));
    }

    #[test]
    fn a_handle_moves_only_its_sides() {
        let to = Point::new(250.0, 130.0);
        for (direction, expected) in ALL.into_iter().zip([
            Rect::new(250.0, 130.0, 300.0, 200.0),
            Rect::new(100.0, 130.0, 300.0, 200.0),
            Rect::new(100.0, 130.0, 250.0, 200.0),
            Rect::new(100.0, 100.0, 250.0, 200.0),
            Rect::new(100.0, 100.0, 250.0, 130.0),
            Rect::new(100.0, 100.0, 300.0, 130.0),
            Rect::new(250.0, 100.0, 300.0, 130.0),
            Rect::new(250.0, 100.0, 300.0, 200.0),
        ]) {
            assert_eq!(resized(AREA, direction, to, FREE), expected, "{direction:?}");
        }
    }

    #[test]
    fn pulled_over_the_other_side_a_box_flips() {
        let corner = resized(AREA, MarkDirection::TopLeft, Point::new(350.0, 260.0), FREE);
        assert_eq!(corner, Rect::new(300.0, 200.0, 350.0, 260.0));
        let side = resized(AREA, MarkDirection::Right, Point::new(40.0, 0.0), FREE);
        assert_eq!(side, Rect::new(40.0, 100.0, 100.0, 200.0));
        let corner = resized(AREA, MarkDirection::BottomRight, Point::new(0.0, 50.0), PROPORTIONAL);
        assert_eq!(corner, Rect::new(0.0, 50.0, 100.0, 100.0));
    }

    #[test]
    fn keeps_proportions_and_the_middle_on_request() {
        let to = Point::new(500.0, 210.0);
        let corner = resized(AREA, MarkDirection::BottomRight, to, PROPORTIONAL);
        assert_eq!(corner, Rect::new(100.0, 100.0, 500.0, 300.0));
        let side = resized(AREA, MarkDirection::Right, to, PROPORTIONAL);
        assert_eq!(side, Rect::new(100.0, 50.0, 500.0, 250.0));
        let corner = resized(AREA, MarkDirection::BottomRight, Point::new(250.0, 160.0), FROM_CENTER);
        assert_eq!(corner, Rect::new(150.0, 140.0, 250.0, 160.0));
        let corner = resized(AREA, MarkDirection::TopRight, Point::new(250.0, 140.0), BOTH);
        assert_eq!(corner, Rect::new(150.0, 125.0, 250.0, 175.0));
    }

    #[test]
    fn a_box_never_vanishes() {
        let corner = resized(AREA, MarkDirection::BottomRight, Point::new(100.0, 100.0), FREE);
        assert_eq!((corner.width(), corner.height()), (SHORTEST, SHORTEST));
        for area in [Rect::new(5.0, 5.0, 5.0, 5.0), Rect::new(LIMIT - 10.0, 0.0, LIMIT, 10.0)] {
            for modifiers in [FREE, PROPORTIONAL, FROM_CENTER, BOTH] {
                let Rect { x0, y0, x1, y1 } = resized(area, MarkDirection::TopLeft, Point::new(LIMIT, 9.0), modifiers);
                assert!(x1 >= x0 + SHORTEST && y1 >= y0 + SHORTEST, "{area} with {modifiers:?}");
            }
        }
        assert_eq!(lengthened(AREA), AREA);
        assert_eq!(lengthened(Rect::new(96.1, 0.0, 100.1, 0.5)), Rect::new(96.1, 0.0, 100.1, SHORTEST));
    }

    #[test]
    fn scales_from_the_opposite_corner() {
        let limit = |factor: f64| factor.clamp(0.25, 3.0);
        let pulled = |x: f64, y: f64| scaled(AREA, MarkDirection::BottomRight, Point::new(x, y), false, limit);
        assert_eq!(pulled(500.0, 300.0), (2.0, Point::new(300.0, 200.0)));
        assert_eq!(pulled(100.0, 100.0), (0.25, Point::new(125.0, 112.5)));
        assert_eq!(pulled(-300.0, -100.0), (2.0, Point::new(-100.0, 0.0)));
        assert_eq!(pulled(2100.0, 1100.0), (3.0, Point::new(400.0, 250.0)));
        // The part of the way that leads across the diagonal does not count.
        assert_eq!(pulled(500.0 - 50.0, 300.0 + 100.0), (2.0, Point::new(300.0, 200.0)));
        let centered = scaled(AREA, MarkDirection::TopLeft, Point::new(0.0, 50.0), true, limit);
        assert_eq!(centered, (2.0, Point::new(200.0, 150.0)));
    }
}
