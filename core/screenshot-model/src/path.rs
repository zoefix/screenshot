//! Builds paths step by step.

use std::f64::consts::PI;

use kurbo::{Point, Rect, Vec2};

use crate::geometry::unit;
use crate::picture::{MarkPath, MarkStep};

/// How far the system's corner reaches along each edge, as a multiple of the radius.
const EXTENT: f64 = 1.528665;

/// The system's corner, which leaves the straight edges more gently than a circle: cubics from one edge to the other,
/// as distances from the corner along both edges, for a radius of 1. Each begins where the one before ends.
const CORNER: [[(f64, f64); 3]; 3] = [
    [(1.088490, 0.0), (0.868407, 0.0), (0.631494, 0.074911)],
    [(0.372824, 0.169060), (0.169060, 0.372824), (0.074911, 0.631494)],
    [(0.0, 0.868407), (0.0, 1.088490), (0.0, 1.528665)],
];

/// How long the handles of a cubic are that looks like a quarter of a circle, as a share of the radius.
const QUARTER: f64 = 0.5522847498;

/// A path that knows how far it has got.
#[derive(Debug)]
pub(crate) struct Outline {
    steps: Vec<MarkStep>,
    position: Point,
}

impl Outline {
    pub(crate) fn new(start: Point) -> Self {
        Self { steps: vec![MarkStep::Move { to: start.into() }], position: start }
    }

    pub(crate) fn line_to(&mut self, to: Point) {
        self.steps.push(MarkStep::Line { to: to.into() });
        self.position = to;
    }

    pub(crate) fn curve_to(&mut self, control1: Point, control2: Point, to: Point) {
        self.steps.push(MarkStep::Curve { control1: control1.into(), control2: control2.into(), to: to.into() });
        self.position = to;
    }

    /// Goes towards a corner and turns to the next point before it gets there, in an arc of the given radius or of the
    /// largest one that the sides have room for.
    pub(crate) fn turn(&mut self, corner: Point, next: Point, radius: f64) {
        let room = self.position.distance(corner).min(next.distance(corner));
        if room < 1e-9 {
            return self.line_to(corner);
        }
        let (back, ahead) = (unit(self.position - corner), unit(next - corner));
        let angle = back.cross(ahead).abs().atan2(back.dot(ahead));
        let half = (angle / 2.0).tan();
        let distance = (radius / half).min(room);
        let handle = 4.0 / 3.0 * ((PI - angle) / 4.0).tan() * distance * half;
        let (start, end) = (corner + back * distance, corner + ahead * distance);
        self.line_to(start);
        self.curve_to(start - back * handle, end - ahead * handle, end);
    }

    /// Goes on through all points in a smooth curve.
    pub(crate) fn follow(&mut self, points: &[Point]) {
        if let Some(&first) = points.first() {
            self.line_to(first);
        }
        for [control1, control2, to] in smooth(points) {
            self.curve_to(control1, control2, to);
        }
    }

    pub(crate) fn open(self) -> MarkPath {
        MarkPath { steps: self.steps, even_odd: false }
    }

    pub(crate) fn close(mut self) -> MarkPath {
        self.steps.push(MarkStep::Close);
        self.open()
    }
}

/// A smooth curve through all points, from the first one on: two control points and the end of each piece. This is a
/// centripetal Catmull-Rom spline, whose pieces never have loops, however uneven the distances are.
pub(crate) fn smooth(points: &[Point]) -> impl Iterator<Item = [Point; 3]> {
    points.array_windows::<2>().enumerate().map(move |(index, &[from, to])| {
        // Both ends go on straight.
        let before = if index > 0 { points[index - 1] } else { from - (to - from) };
        let after = points.get(index + 2).copied().unwrap_or(to + (to - from));
        let third = pace(from, to) / 3.0;
        [from + slope(before, from, to) * third, to - slope(from, to, after) * third, to]
    })
}

/// The direction and the speed at which the curve passes the middle one of three points.
fn slope(before: Point, at: Point, after: Point) -> Vec2 {
    let (arriving, leaving) = (pace(before, at), pace(at, after));
    (at - before) / arriving - (after - before) / (arriving + leaving) + (after - at) / leaving
}

/// The time the curve takes from one point to the next, never none at all.
fn pace(from: Point, to: Point) -> f64 {
    from.distance(to).max(1e-6).sqrt()
}

/// A rectangle with the corners of the system. The radius is limited to what the shorter sides have room for.
pub(crate) fn rounded(area: Rect, radius: f64) -> MarkPath {
    let radius = radius.min(area.width().min(area.height()) / 2.0 / EXTENT);
    let (left, up) = (Vec2::new(-1.0, 0.0), Vec2::new(0.0, -1.0));
    // Clockwise, each with the way back along the edge before it and the way ahead along the next one.
    let corners = [
        (Point::new(area.x1, area.y0), left, -up),
        (Point::new(area.x1, area.y1), up, left),
        (Point::new(area.x0, area.y1), -left, up),
        (Point::new(area.x0, area.y0), -up, -left),
    ];
    let mut outline = Outline::new(area.origin() - left * (radius * EXTENT));
    for (corner, back, ahead) in corners {
        outline.line_to(corner + back * (radius * EXTENT));
        if radius > 0.0 {
            for curve in CORNER {
                let [control1, control2, to] =
                    curve.map(|(along, across)| corner + back * (radius * along) + ahead * (radius * across));
                outline.curve_to(control1, control2, to);
            }
        }
    }
    outline.close()
}

pub(crate) fn ellipse(area: Rect) -> MarkPath {
    let center = area.center();
    let (right, down) = (Vec2::new(area.width() / 2.0, 0.0), Vec2::new(0.0, area.height() / 2.0));
    let mut outline = Outline::new(center - down);
    for (from, to) in [(-down, right), (right, down), (down, -right), (-right, -down)] {
        outline.curve_to(center + from + to * QUARTER, center + to + from * QUARTER, center + to);
    }
    outline.close()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_near(actual: impl Into<Point>, x: f64, y: f64) {
        let actual = actual.into();
        assert!(actual.distance(Point::new(x, y)) < 1e-6, "{actual} instead of ({x}, {y})");
    }

    #[test]
    fn turns_a_corner_in_an_arc() {
        let mut outline = Outline::new(Point::ZERO);
        outline.turn(Point::new(50.0, 0.0), Point::new(50.0, 50.0), 10.0);
        let path = outline.open();
        let [_, MarkStep::Line { to: start }, MarkStep::Curve { control1, control2, to }] = path.steps[..] else {
            panic!("{path:?}")
        };
        assert_near(start, 40.0, 0.0);
        assert_near(control1, 40.0 + 5.522847498, 0.0);
        assert_near(control2, 50.0, 10.0 - 5.522847498);
        assert_near(to, 50.0, 10.0);
    }

    #[test]
    fn an_arc_is_never_larger_than_its_sides() {
        let corner = Point::new(50.0, 0.0);
        for (next, radius) in [(Point::new(50.0, 4.0), 10.0), (Point::new(0.0, 0.0), 1.0), (corner, 1.0)] {
            let mut outline = Outline::new(Point::ZERO);
            outline.turn(corner, next, radius);
            outline.turn(next, next, radius);
            let bounds = outline.open().bounds();
            assert!(bounds.is_finite() && bounds.x0 >= -1e-6 && bounds.x1 <= 50.0 + 1e-6, "{bounds}");
        }
    }

    #[test]
    fn rounds_the_corners_like_the_system() {
        let path = rounded(Rect::new(0.0, 0.0, 200.0, 100.0), 20.0);
        // On its diagonal the corner lies 0.2915 radii away from each edge.
        for (x, y) in [(5.6, 5.6), (194.4, 5.6), (194.4, 94.4), (5.6, 94.4)] {
            assert!(!path.contains(Point::new(x, y)), "{x}, {y}");
        }
        for (x, y) in [(6.1, 6.1), (193.9, 6.1), (193.9, 93.9), (6.1, 93.9), (0.5, 50.0), (100.0, 99.5)] {
            assert!(path.contains(Point::new(x, y)), "{x}, {y}");
        }
        assert_eq!(path.bounds(), Rect::new(0.0, 0.0, 200.0, 100.0));
        let MarkStep::Move { to } = path.steps[0] else { panic!("{path:?}") };
        assert_near(to, 20.0 * EXTENT, 0.0);
    }

    #[test]
    fn the_shorter_sides_limit_the_radius() {
        let area = Rect::new(0.0, 0.0, 80.0, 40.0);
        assert_eq!(rounded(area, 1000.0), rounded(area, 20.0 / EXTENT));
        let square = rounded(area, 0.0);
        assert_eq!(square.steps.len(), 6);
        assert!(square.contains(Point::new(0.1, 0.1)));
        assert_eq!(square.bounds(), area);
    }

    #[test]
    fn an_ellipse_fills_its_box() {
        let path = ellipse(Rect::new(10.0, 20.0, 110.0, 80.0));
        assert_eq!(path.bounds(), Rect::new(10.0, 20.0, 110.0, 80.0));
        for index in 0..36 {
            let (sine, cosine) = (f64::from(index) * PI / 18.0).sin_cos();
            let at = |share: f64| Point::new(60.0 + 50.0 * share * cosine, 50.0 + 30.0 * share * sine);
            assert!(path.contains(at(0.995)) && !path.contains(at(1.005)), "{index}");
        }
    }

    #[test]
    fn a_smooth_curve_passes_all_points() {
        let points = [(0.0, 0.0), (10.0, 0.0), (10.0, 0.5), (60.0, 40.0), (60.0, 90.0)].map(|(x, y)| Point::new(x, y));
        let pieces: Vec<[Point; 3]> = smooth(&points).collect();
        assert_eq!(pieces.iter().map(|piece| piece[2]).collect::<Vec<Point>>(), points[1..]);
        for (index, [piece, next]) in pieces.array_windows::<2>().enumerate() {
            // The direction does not change where two pieces meet.
            let (arriving, leaving) = (piece[2] - piece[1], next[0] - piece[2]);
            assert!(unit(arriving).dot(unit(leaving)) > 0.999_999, "{index}");
        }
    }

    #[test]
    fn a_smooth_curve_through_a_line_is_the_line() {
        let points = [1.0, 2.0, 4.5, 5.0, 40.0].map(|x| Point::new(x, 7.0));
        let mut before = 1.0;
        for [control1, control2, to] in smooth(&points) {
            let between = before..to.x;
            assert!([control1, control2].iter().all(|control| control.y == 7.0 && between.contains(&control.x)));
            before = to.x;
        }
        assert_eq!(smooth(&points[..1]).count(), 0);
        assert_eq!(smooth(&[]).count(), 0);
    }

    #[test]
    fn points_on_top_of_each_other_do_no_harm() {
        let point = Point::new(3.0, 4.0);
        for points in [vec![point; 5], vec![point, Point::ZERO, Point::ZERO, point]] {
            assert!(smooth(&points).flatten().all(|point| point.is_finite() && point.distance(Point::ZERO) < 10.0));
        }
    }
}
