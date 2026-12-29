//! Lines drawn by hand: those of the pen and of the highlighter.

use std::sync::Arc;

use kurbo::{Line, ParamCurveNearest, Point, Rect, Vec2};

use crate::geometry::{enclosing, snapped};
use crate::path::{Outline, rounded, smooth};
use crate::picture::{MarkCommand, MarkPath};
use crate::style::MarkStyle;

/// A line has at most so many points. The last one follows the pointer even then.
pub(crate) const MAX_POINTS: usize = 100_000;

/// How far apart the points of a line are at least. The highlighter is so thick that it needs fewer of them, and its
/// ends get a steadier direction.
pub(crate) const PEN_SPACING: f64 = 3.0;
pub(crate) const HIGHLIGHTER_SPACING: f64 = 8.0;

/// The radius of the corners of a straight bar.
const BAR_CORNER: f64 = 3.0;

#[derive(Debug, Clone)]
pub(crate) struct Stroke {
    /// Shared with the history, because there may be many.
    points: Arc<[Point]>,
    /// How far the line was moved since it was drawn.
    offset: Vec2,
}

impl PartialEq for Stroke {
    fn eq(&self, other: &Self) -> bool {
        self.points().eq(other.points())
    }
}

impl Stroke {
    pub(crate) fn new(points: &[Point]) -> Self {
        Self { points: points.into(), offset: Vec2::ZERO }
    }

    /// A horizontal bar, or an upright one if that gets longer than it is thick.
    pub(crate) fn bar(from: Point, to: Point, thickness: f64) -> Self {
        let way = to - from;
        let is_upright = way.y.abs() > way.x.abs().max(thickness);
        Self::new(&[from, if is_upright { Point::new(from.x, to.y) } else { Point::new(to.x, from.y) }])
    }

    pub(crate) fn points(&self) -> impl Iterator<Item = Point> {
        let offset = self.offset;
        self.points.iter().map(move |point| snapped(*point + offset))
    }

    pub(crate) fn moved(&self, by: Vec2) -> Self {
        let offset = snapped((self.offset + by).to_point()).to_vec2();
        Self { points: Arc::clone(&self.points), offset }
    }

    /// The same line with its points somewhere else.
    pub(crate) fn mapped(&self, map: impl Fn(Point) -> Point) -> Self {
        Self { points: self.points().map(map).collect(), offset: Vec2::ZERO }
    }

    /// The box around the points, without the thickness of the line.
    pub(crate) fn bounds(&self) -> Rect {
        enclosing(self.points())
    }

    pub(crate) fn pen_area(&self, style: &MarkStyle) -> Rect {
        self.bounds().inflate(style.width / 2.0, style.width / 2.0)
    }

    pub(crate) fn highlighter_area(&self, style: &MarkStyle) -> Rect {
        let half = style.size / 2.0;
        self.bar_area(half).unwrap_or_else(|| self.bounds().inflate(half, half))
    }

    /// The box of a straight bar, if the line is one. It ends exactly where the line does.
    fn bar_area(&self, half: f64) -> Option<Rect> {
        let [from, to] = self.points[..] else { return None };
        match (from.x == to.x, from.y == to.y) {
            (false, true) => Some(self.bounds().inflate(0.0, half)),
            (true, false) => Some(self.bounds().inflate(half, 0.0)),
            _ => None,
        }
    }

    pub(crate) fn is_hit(&self, at: Point, distance: f64) -> bool {
        // The curve is so close to its points that straight lines between them do as well.
        let points: Vec<Point> = self.points().collect();
        let mut lines = points.array_windows::<2>().map(|&[from, to]| Line::new(from, to));
        lines.any(|line| line.nearest(at, 0.0).distance_sq <= distance * distance)
    }

    pub(crate) fn pen_commands(&self, style: &MarkStyle) -> Vec<MarkCommand> {
        let line = |path| MarkCommand::line(path, style.color, style.width);
        self.curve(PEN_SPACING).map(line).into_iter().collect()
    }

    pub(crate) fn highlighter_commands(&self, style: &MarkStyle) -> Vec<MarkCommand> {
        if let Some(bar) = self.bar_area(style.size / 2.0) {
            let path = rounded(bar, BAR_CORNER);
            return vec![MarkCommand::Fill { path, color: style.color, opacity: 1.0, multiply: true, shadow: false }];
        }
        let stroke = |path| MarkCommand::Stroke {
            path,
            color: style.color,
            opacity: 1.0,
            width: style.size,
            round: false,
            multiply: true,
            shadow: false,
        };
        self.curve(HIGHLIGHTER_SPACING).map(stroke).into_iter().collect()
    }

    /// A smooth curve close to the points, which begins and ends exactly where they do.
    fn curve(&self, spacing: f64) -> Option<MarkPath> {
        let points = steadied(&self.points().collect::<Vec<Point>>(), spacing);
        let mut outline = Outline::new(*points.first()?);
        if let [_, to] = points[..] {
            outline.line_to(to);
        } else {
            for [control1, control2, to] in smooth(&points) {
                outline.curve_to(control1, control2, to);
            }
        }
        (points.len() > 1).then(|| outline.open())
    }
}

/// Adds the place of the pointer to a line that is being drawn. It is always the last point of the line, and stays part
/// of it when the pointer goes on if it is far enough away from the point before.
pub(crate) fn extend(points: &mut Vec<Point>, to: Point, spacing: f64) {
    let is_settled = match points[..] {
        [.., before, last] => before.distance(last) >= spacing && points.len() < MAX_POINTS,
        _ => true,
    };
    match points.last_mut() {
        Some(last) if *last == to || !is_settled => *last = to,
        _ => points.push(to),
    }
}

/// The points without the trembling of the hand: each gives way to its neighbors, the more the closer they are.
fn steadied(points: &[Point], spacing: f64) -> Vec<Point> {
    let mut steady = points.to_vec();
    for (target, [before, point, after]) in steady.iter_mut().skip(1).zip(points.array_windows::<3>()) {
        let weight = |neighbor: Point| (-0.5 * neighbor.distance_squared(*point) / (spacing * spacing)).exp();
        let (earlier, later) = (weight(*before), weight(*after));
        *target += ((*before - *point) * earlier + (*after - *point) * later) / (1.0 + earlier + later);
    }
    steady
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::MarkPoint;
    use crate::picture::MarkStep;
    use crate::style::{MarkTool, mark_style};

    fn traced(way: impl IntoIterator<Item = Point>) -> Vec<Point> {
        let mut points = Vec::new();
        for point in way {
            extend(&mut points, point, PEN_SPACING);
        }
        points
    }

    /// A circle in steps of a third of a point, on whole points like the pointer of a mouse.
    fn circle() -> impl Iterator<Item = Point> {
        (0..=1200).map(|step| {
            let (sine, cosine) = (f64::from(step) * std::f64::consts::PI / 600.0).sin_cos();
            Point::new((100.0 + 60.0 * cosine).round(), (100.0 + 60.0 * sine).round())
        })
    }

    #[test]
    fn keeps_few_points_and_always_the_last_one() {
        let mut points = Vec::new();
        for point in circle() {
            extend(&mut points, point, PEN_SPACING);
            assert_eq!(points.last(), Some(&point));
        }
        assert!((60..=130).contains(&points.len()), "{}", points.len());
        assert_eq!(points[0], Point::new(160.0, 100.0));
        let (_, settled) = points.split_last().unwrap();
        assert!(settled.array_windows::<2>().all(|[from, to]| from.distance(*to) >= PEN_SPACING));
    }

    #[test]
    fn a_pointer_that_rests_adds_nothing() {
        let (near, far) = (Point::new(5.0, 5.0), Point::new(50.0, 5.0));
        assert_eq!(traced([near; 9]), [near]);
        assert_eq!(traced([near, far, far, far]), [near, far]);
    }

    #[test]
    fn a_full_line_still_follows_the_pointer() {
        let mut points: Vec<Point> = (0..MAX_POINTS as u32).map(|x| Point::new(f64::from(x) * 5.0, 0.0)).collect();
        extend(&mut points, Point::new(7.0, 700.0), PEN_SPACING);
        assert_eq!((points.len(), points.last()), (MAX_POINTS, Some(&Point::new(7.0, 700.0))));
    }

    #[test]
    fn the_curve_of_a_circle_is_round() {
        let path = Stroke::new(&traced(circle())).curve(PEN_SPACING).unwrap();
        for step in &path.steps {
            let (MarkStep::Move { to } | MarkStep::Curve { to, .. }) = *step else { panic!("{step:?}") };
            let radius = Point::from(to).distance(Point::new(100.0, 100.0));
            assert!((radius - 60.0).abs() < 0.8, "{radius} at {to:?}");
        }
    }

    #[test]
    fn the_curve_stays_close_to_the_points() {
        let zigzag = (0..40).map(|x| Point::new(f64::from(x) * 4.0, if x % 2 == 0 { 0.0 } else { 9.0 }));
        let points: Vec<Point> = zigzag.collect();
        let path = Stroke::new(&points).curve(PEN_SPACING).unwrap();
        for point in &points {
            assert!(path.passes(*point, 0.5), "{point}");
        }
        assert_eq!(path.steps[0], MarkStep::Move { to: points[0].into() });
        let Some(MarkStep::Curve { to, .. }) = path.steps.last() else { panic!("{path:?}") };
        assert_eq!(Point::from(*to), points[39]);
    }

    #[test]
    fn trembling_disappears_and_corners_stay() {
        let trembling: Vec<Point> =
            (0..50).map(|x| Point::new(f64::from(x) * 3.0, if x % 2 == 0 { 0.5 } else { -0.5 })).collect();
        let steady = steadied(&trembling, PEN_SPACING);
        assert!(steady[1..49].iter().all(|point| point.y.abs() < 0.1));
        assert_eq!((steady[0], steady[49]), (trembling[0], trembling[49]));

        // Of a fast movement the points are far apart, and none of them is an accident.
        let corner = [Point::new(0.0, 0.0), Point::new(40.0, 0.0), Point::new(40.0, 40.0)];
        assert!(steadied(&corner, PEN_SPACING)[1].distance(corner[1]) < 1e-6);
    }

    #[test]
    fn two_points_make_a_straight_line() {
        let points = [Point::new(1.0, 2.0), Point::new(30.0, 40.0)];
        let [from, to] = points.map(MarkPoint::from);
        let steps = Stroke::new(&points).curve(PEN_SPACING).unwrap().steps;
        assert_eq!(steps, [MarkStep::Move { to: from }, MarkStep::Line { to }]);
        assert_eq!(Stroke::new(&points[..1]).curve(PEN_SPACING), None);
        assert_eq!(Stroke::new(&[]).curve(PEN_SPACING), None);
    }

    #[test]
    fn a_bar_is_horizontal_unless_it_is_long_enough_to_be_upright() {
        let bar = |x: f64, y: f64| Stroke::bar(Point::new(10.0, 50.0), Point::new(x, y), 20.0);
        assert_eq!(bar(110.0, 58.0).bounds(), Rect::new(10.0, 50.0, 110.0, 50.0));
        assert_eq!(bar(12.0, 58.0).bounds(), Rect::new(10.0, 50.0, 12.0, 50.0));
        assert_eq!(bar(12.0, 90.0).bounds(), Rect::new(10.0, 50.0, 10.0, 90.0));

        let style = mark_style(MarkTool::Highlighter);
        for (bar, area) in [
            (bar(110.0, 58.0), Rect::new(10.0, 40.0, 110.0, 60.0)),
            (bar(12.0, 90.0), Rect::new(0.0, 50.0, 20.0, 90.0)),
        ] {
            assert_eq!(bar.highlighter_area(&style), area);
            let commands = bar.highlighter_commands(&style);
            let [MarkCommand::Fill { path, multiply: true, shadow: false, .. }] = &commands[..] else {
                panic!("{commands:?}")
            };
            assert_eq!(path.bounds(), area);
        }
    }

    #[test]
    fn a_moved_line_shares_its_points() {
        let stroke = Stroke::new(&traced(circle()));
        let moved = stroke.moved(Vec2::new(0.1, -7.0)).moved(Vec2::new(0.2, 3.0));
        assert!(Arc::ptr_eq(&stroke.points, &moved.points));
        assert_eq!(moved.points().next(), Some(Point::new(160.3, 96.0)));
        assert_ne!(moved, stroke);
        assert_eq!(moved.moved(Vec2::new(-0.3, 4.0)), stroke);
    }

    #[test]
    fn is_hit_only_near_the_line() {
        let stroke = Stroke::new(&[Point::new(0.0, 0.0), Point::new(100.0, 0.0), Point::new(100.0, 100.0)]);
        assert!(stroke.is_hit(Point::new(50.0, 4.0), 5.0));
        assert!(stroke.is_hit(Point::new(104.0, 60.0), 5.0));
        assert!(!stroke.is_hit(Point::new(50.0, 50.0), 5.0));
    }
}
