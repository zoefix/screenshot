//! Arrows, straight and bent, and lines without a head.

use std::f64::consts::PI;

use kurbo::{Line, ParamCurve, ParamCurveArclen, ParamCurveDeriv, ParamCurveNearest, Point, QuadBez, Rect, Vec2};

use crate::geometry::{enclosing, left_of, placed, unit};
use crate::path::Outline;
use crate::picture::{MarkCommand, MarkPath};
use crate::selection::{MarkDirection, MarkHandle};
use crate::style::{MarkLine, MarkStyle};

/// The measures of an arrow in multiples of its width: how wide the tail is and the neck, where the shaft meets the
/// head, how long and how wide the head is, and the radius of its corners. The tail ends in a half circle.
const TAIL: f64 = 0.35;
const NECK: f64 = 1.1;
const HEAD_LENGTH: f64 = 4.4;
const HEAD_WIDTH: f64 = 4.6;
const CORNER: f64 = 0.25;

/// How far the barbs lie behind the neck, as a share of the length of the head.
const SWEEP: f64 = 0.18;

/// The longest head, as a share of the whole arrow. A shorter arrow gets narrower as well.
const LONGEST_HEAD: f64 = 0.45;

/// How far aside the middle of an arrow is that has just been bent, as a share of its length.
const BEND: f64 = 0.12;

/// Pulled less than this away from where it is on a straight line, the middle does not bend an arrow. In points.
const STRAIGHT: f64 = 3.0;

/// The shortest an arrow can get by pulling its ends, in points.
const SHORTEST: f64 = 4.0;

/// Points on each side of a bent shaft.
const RIBS: u32 = 16;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Arrow {
    pub from: Point,
    pub to: Point,
    /// The point halfway that a bent arrow passes. A straight one has none.
    pub middle: Option<Point>,
}

impl Arrow {
    pub(crate) fn new(from: Point, to: Point, line: MarkLine) -> Self {
        Self { from, to, middle: None }.styled(line)
    }

    /// The arrow that is drawn from one point to another. `notched` turns it to the nearest step of 15°.
    pub(crate) fn drawn(from: Point, to: Point, line: MarkLine, notched: bool) -> Self {
        let way = if notched { notch(to - from) } else { to - from };
        Self::new(from, placed(from + way), line)
    }

    /// The arrow with another kind of line. If that is bent and the arrow is not yet, its middle moves to the left.
    pub(crate) fn styled(self, line: MarkLine) -> Self {
        let Self { from, to, middle } = self;
        let aside = || placed(from.midpoint(to) + left_of(to - from) * BEND);
        Self { from, to, middle: (line == MarkLine::Bent).then(|| middle.unwrap_or_else(aside)) }
    }

    /// The same arrow with its points somewhere else.
    pub(crate) fn mapped(&self, map: impl Fn(Point) -> Point) -> Self {
        Self { from: map(self.from), to: map(self.to), middle: self.middle.map(map) }
    }

    /// The box around everything but the shadow.
    pub(crate) fn bounds(&self, style: &MarkStyle) -> Rect {
        let line = enclosing([self.from, self.to]);
        if style.line == MarkLine::Plain {
            return line.inflate(style.width / 2.0, style.width / 2.0);
        }
        self.outline(style.width).map_or(line, |outline| outline.bounds())
    }

    pub(crate) fn is_hit(&self, style: &MarkStyle, at: Point, reach: f64) -> bool {
        if style.line == MarkLine::Plain {
            let distance = reach + style.width / 2.0;
            return Line::new(self.from, self.to).nearest(at, 0.0).distance_sq <= distance * distance;
        }
        self.outline(style.width).is_some_and(|outline| outline.contains(at) || outline.passes(at, reach))
    }

    pub(crate) fn commands(&self, style: &MarkStyle) -> Vec<MarkCommand> {
        if style.line != MarkLine::Plain {
            let fill = |outline| MarkCommand::fill(outline, style.color, true);
            return self.outline(style.width).map(fill).into_iter().collect();
        }
        if self.from == self.to {
            return Vec::new();
        }
        let mut line = Outline::new(self.from);
        line.line_to(self.to);
        vec![MarkCommand::line(line.open(), style.color, style.width)]
    }

    /// Both ends, and the middle. A line without a head has none to pull, because bent it would be an arrow.
    pub(crate) fn handles(&self, line: MarkLine) -> Vec<MarkHandle> {
        let halfway = self.middle.unwrap_or(self.from.midpoint(self.to));
        let positions = [Some(self.from), Some(self.to), (line != MarkLine::Plain).then_some(halfway)];
        let direction = MarkDirection::Any;
        let handle = |(index, at): (u32, Point)| MarkHandle { index, position: at.into(), direction };
        (0..).zip(positions.into_iter().flatten()).map(handle).collect()
    }

    /// Moves a handle to a point. Returns the kind of line the arrow has then.
    pub(crate) fn pull(&mut self, index: u32, to: Point, line: MarkLine, notched: bool) -> MarkLine {
        let before = *self;
        match index {
            0 => self.from = aim(self.to, to, notched),
            1 => self.to = aim(self.from, to, notched),
            _ => {
                let is_bent = to.distance(self.from.midpoint(self.to)) >= STRAIGHT;
                self.middle = is_bent.then(|| placed(to));
                return if is_bent { MarkLine::Bent } else { MarkLine::Arrow };
            }
        }
        self.middle = before.middle.map(|middle| before.carry(middle, self));
        line
    }

    /// Where a point that belongs to this arrow is on another one, which is moved, turned, and longer or shorter.
    fn carry(&self, point: Point, other: &Self) -> Point {
        let (old, new) = (self.to - self.from, other.to - other.from);
        if old == Vec2::ZERO {
            return point;
        }
        // As complex numbers: the way to the point, divided by the old line and multiplied by the new one.
        let share = (point - self.from).rotate_scale(Vec2::new(old.x, -old.y)) / old.hypot2();
        placed(other.from + share.rotate_scale(new))
    }

    /// The shape of the arrow, if it is long enough to have one. The rounded tip ends exactly where the arrow does.
    fn outline(&self, width: f64) -> Option<MarkPath> {
        let Self { from, to, middle } = *self;
        let length = match middle {
            Some(middle) => through(from, middle, to).arclen(0.1).max(0.0),
            None => from.distance(to),
        };
        if length < 0.1 {
            return None;
        }
        let width = width.min(LONGEST_HEAD * length / HEAD_LENGTH);
        let Spine { shaft, heading, width } = match middle {
            Some(middle) => Spine::bent(from, middle, to, length, width),
            None => Spine::straight(from, to, width),
        };

        let tip = to + heading * (rounded_off() * width);
        let barbs = tip - heading * (HEAD_LENGTH * width);
        let aside = left_of(heading) * (width / 2.0);
        let (barb_left, barb_right) = (barbs + aside * HEAD_WIDTH, barbs - aside * HEAD_WIDTH);
        let (neck_left, neck_right) = (shaft.p2 + aside * NECK, shaft.p2 - aside * NECK);
        let tail = left_of(unit(shaft.p1 - from)) * (TAIL * width / 2.0);
        let ribs = if middle.is_some() { ribs(&shaft, width) } else { Vec::new() };
        let left: Vec<Point> = ribs.iter().map(|(at, rib)| *at + *rib).collect();
        let right: Vec<Point> = ribs.iter().rev().map(|(at, rib)| *at - *rib).collect();
        let radius = CORNER * width;

        let mut outline = Outline::new(from);
        outline.turn(from + tail, left.first().copied().unwrap_or(neck_left), TAIL * width / 2.0);
        outline.follow(&left);
        outline.turn(neck_left, barb_left, radius);
        outline.turn(barb_left, tip, radius);
        outline.turn(tip, barb_right, radius);
        outline.turn(barb_right, neck_right, radius);
        outline.turn(neck_right, right.first().copied().unwrap_or(from - tail), radius);
        outline.follow(&right);
        outline.turn(from - tail, from, TAIL * width / 2.0);
        Some(outline.close())
    }
}

/// The line along the middle of an arrow: a shaft that may be bent, and a head that goes on straight from its end.
struct Spine {
    shaft: QuadBez,
    /// The direction of the head, with a length of 1.
    heading: Vec2,
    /// The width of an arrow that fits.
    width: f64,
}

impl Spine {
    fn straight(from: Point, to: Point, width: f64) -> Self {
        let heading = unit(to - from);
        let neck = to - heading * (neck_to_tip() * width);
        Self { shaft: QuadBez::new(from, from.midpoint(neck), neck), heading, width }
    }

    /// Passes `middle` where a straight arrow has its middle, and goes over into the head without a kink.
    fn bent(from: Point, middle: Point, to: Point, length: f64, width: f64) -> Self {
        let head = neck_to_tip() * width;
        let halfway = 0.5 * length / (length - head);
        // How much each of the three points of the shaft has to say there. Only the control point is unknown. Together
        // with the head it has to lie on one line, which leaves a single direction for that.
        let (start, control, end) = ((1.0 - halfway).powi(2), 2.0 * halfway * (1.0 - halfway), halfway.powi(2));
        let origin = ((middle.to_vec2() - from.to_vec2() * start - to.to_vec2() * end) / control).to_point();
        let heading = unit(to - origin);
        // A sharp bend has room only for a smaller head.
        let room = origin.distance(to) / (1.0 + end / control);
        let width = width * (0.9 * room / head).clamp(0.2, 1.0);
        let head = heading * (neck_to_tip() * width);
        Self { shaft: QuadBez::new(from, origin + head * (end / control), to - head), heading, width }
    }
}

/// The curve that passes a point halfway.
fn through(from: Point, middle: Point, to: Point) -> QuadBez {
    QuadBez::new(from, middle + (middle - from.midpoint(to)), to)
}

/// How much the rounding takes off the tip, in widths of the arrow.
fn rounded_off() -> f64 {
    let half = HEAD_WIDTH / 2.0;
    CORNER * (half.hypot(HEAD_LENGTH) / half - 1.0)
}

/// The distance from the neck to the rounded tip, in widths of the arrow.
fn neck_to_tip() -> f64 {
    HEAD_LENGTH * (1.0 - SWEEP) - rounded_off()
}

/// Points along a bent shaft that widens evenly, each with the way from there to its left side. Both ends are left to
/// the corners.
fn ribs(shaft: &QuadBez, width: f64) -> Vec<(Point, Vec2)> {
    let share = |length: f64, side: Vec2| (length * width / (2.0 * side.hypot())).min(0.25);
    let first = share(TAIL, shaft.p1 - shaft.p0);
    let last = 1.0 - share(2.0 * CORNER, shaft.p2 - shaft.p1);
    let rib = |index: u32| {
        let t = first + (last - first) * f64::from(index) / f64::from(RIBS);
        let half = (TAIL + (NECK - TAIL) * t) * width / 2.0;
        (shaft.eval(t), left_of(unit(shaft.deriv().eval(t).to_vec2())) * half)
    };
    (0..=RIBS).map(rib).collect()
}

/// Where an end goes that is pulled to a point: never so near to the other end that nothing is left of the arrow.
fn aim(fixed: Point, to: Point, notched: bool) -> Point {
    let way = to - fixed;
    let way = if way.hypot() < SHORTEST { unit(way) * SHORTEST } else { way };
    placed(fixed + if notched { notch(way) } else { way })
}

/// Turns a way to the nearest step of 15°.
fn notch(way: Vec2) -> Vec2 {
    let step = PI / 12.0;
    Vec2::from_angle((way.atan2() / step).round() * step) * way.hypot()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::style::{MarkTool, mark_style};

    fn arrow(x: f64, y: f64) -> Arrow {
        Arrow::new(Point::ZERO, Point::new(x, y), MarkLine::Arrow)
    }

    fn shape(arrow: Arrow) -> MarkPath {
        arrow.outline(4.0).unwrap()
    }

    fn assert_near(actual: Point, x: f64, y: f64, distance: f64) {
        assert!(actual.distance(Point::new(x, y)) <= distance, "{actual} instead of ({x}, {y})");
    }

    #[test]
    fn has_the_measures_of_the_design() {
        // The neck is 13.3 before the tip and the barbs are 16.4.
        let path = shape(arrow(200.0, 0.0));
        let half_width = |x: f64| (1..).map(|step| f64::from(step) * 0.05).find(|y| !path.contains(Point::new(x, *y)));
        for (x, expected) in [(10.0, 0.78), (100.0, 1.5), (180.0, 2.15), (184.5, 2.18), (190.0, 5.83)] {
            let actual = half_width(x).unwrap();
            assert!((actual - expected).abs() < 0.07, "{actual} instead of {expected} at {x}");
        }
        assert!(!path.contains(Point::new(184.5, 5.0)), "between the shaft and a barb");
        assert!(path.contains(Point::new(185.5, 7.0)), "in a barb");
        assert_eq!(path.steps.len(), 16);
    }

    #[test]
    fn reaches_exactly_from_end_to_end() {
        let path = shape(arrow(200.0, 0.0));
        assert!(path.contains(Point::new(0.05, 0.0)) && !path.contains(Point::new(-0.05, 0.0)));
        assert!(path.contains(Point::new(199.95, 0.0)) && !path.contains(Point::new(200.05, 0.0)));
    }

    #[test]
    fn a_short_arrow_is_a_smaller_one() {
        let short = arrow(20.0, 0.0);
        assert_eq!(short.outline(4.0), short.outline(LONGEST_HEAD * 20.0 / HEAD_LENGTH));
        assert_ne!(short.outline(2.0), short.outline(1.9));
        assert_eq!(arrow(0.0, 0.0).outline(4.0), None);
        assert_eq!(arrow(0.0, 0.0).styled(MarkLine::Bent).outline(4.0), None);
    }

    #[test]
    fn a_new_bend_goes_to_the_left() {
        assert_eq!(arrow(200.0, 0.0).styled(MarkLine::Bent).middle, Some(Point::new(100.0, -24.0)));
        let bent = arrow(0.0, 100.0).styled(MarkLine::Bent);
        assert_eq!(bent.middle, Some(Point::new(12.0, 50.0)));
        assert_eq!(bent.styled(MarkLine::Plain).middle, None);
        let own = Arrow { middle: Some(Point::new(50.0, 50.0)), ..bent };
        assert_eq!(own.styled(MarkLine::Bent), own);
    }

    #[test]
    fn a_bent_arrow_passes_its_middle_and_ends_along_the_curve() {
        let (from, to) = (Point::ZERO, Point::new(200.0, 0.0));
        for middle in [Point::new(100.0, -24.0), Point::new(100.0, 70.0), Point::new(60.0, -50.0)] {
            let path = shape(Arrow { from, to, middle: Some(middle) });
            for (at, name) in [(from, "tail"), (middle, "middle"), (to, "tip")] {
                assert!(path.contains(at) || path.passes(at, 0.15), "{name} of {middle}");
            }
            let length = through(from, middle, to).arclen(0.1);
            let Spine { shaft, heading, width } = Spine::bent(from, middle, to, length, 4.0);
            assert_eq!(width, 4.0);
            assert!(unit(shaft.p2 - shaft.p1).dot(heading) > 0.999_999, "no kink at the neck");
            assert_near(shaft.p2 + heading * (neck_to_tip() * 4.0), to.x, to.y, 1e-6);
            assert_near(shaft.eval(0.5 * length / (length - neck_to_tip() * 4.0)), middle.x, middle.y, 1e-6);

            let at = shaft.eval(0.5);
            let aside = left_of(unit(shaft.deriv().eval(0.5).to_vec2())) * 3.0;
            assert!(path.contains(at) && !path.contains(at + aside) && !path.contains(at - aside));
        }
    }

    #[test]
    fn a_hardly_bent_arrow_looks_like_a_straight_one() {
        for length in [12.0, 30.0, 200.0] {
            let straight = arrow(length, 0.0);
            let bent = Arrow { middle: Some(Point::new(length / 2.0, 0.01)), ..straight };
            let edges = |arrow| {
                let Rect { x0, y0, x1, y1 } = shape(arrow).bounds();
                [x0, y0, x1, y1]
            };
            for (straight, bent) in edges(straight).into_iter().zip(edges(bent)) {
                assert!((straight - bent).abs() < 0.1, "{bent} instead of {straight} at a length of {length}");
            }
        }
    }

    #[test]
    fn no_bend_is_too_sharp() {
        for (x, y) in [(75.0, 0.0), (25.0, 0.0), (100.0, 0.0), (0.0, 0.0), (300.0, 1.0), (75.0, 0.01), (1e6, -1e6)] {
            let bounds = shape(Arrow { middle: Some(Point::new(x, y)), ..arrow(100.0, 0.0) }).bounds();
            assert!(bounds.is_finite(), "{x}, {y}");
            assert!(bounds.width() < 4.0 * (100.0 + x.abs() + y.abs()), "{bounds} for {x}, {y}");
        }
        let there_and_back = Arrow { middle: Some(Point::new(50.0, 0.0)), ..arrow(0.0, 0.0) };
        assert!(shape(there_and_back).bounds().is_finite());
    }

    #[test]
    fn a_line_has_round_ends_and_no_head() {
        let line = arrow(30.0, 40.0).styled(MarkLine::Plain);
        let style = MarkStyle { line: MarkLine::Plain, width: 6.0, ..mark_style(MarkTool::Arrow) };
        let commands = line.commands(&style);
        assert!(matches!(commands[..], [MarkCommand::Stroke { round: true, shadow: true, multiply: false, .. }]));
        assert_eq!(line.bounds(&style), Rect::new(-3.0, -3.0, 33.0, 43.0));
        // Five points beside the middle of the line.
        assert!(line.is_hit(&style, Point::new(19.0, 17.0), 2.1));
        assert!(!line.is_hit(&style, Point::new(19.0, 17.0), 1.9));
        assert_eq!(line.handles(MarkLine::Plain).len(), 2);
    }

    #[test]
    fn snaps_to_steps_of_15_degrees() {
        let from = Point::new(10.0, 10.0);
        let drawn = |x: f64, y: f64| Arrow::drawn(from, Point::new(x, y), MarkLine::Arrow, true).to;
        assert_near(drawn(110.0, 13.0), 110.0, 10.0, 0.1);
        assert_near(drawn(9.0, -90.0), 10.0, -90.0, 0.1);
        assert!(((drawn(60.0, 99.0) - from).atan2().to_degrees() - 60.0).abs() < 0.01);
        assert_eq!(drawn(10.0, 10.0), from);
    }

    #[test]
    fn pulling_the_middle_bends() {
        let mut arrow = arrow(100.0, 0.0);
        assert_eq!(arrow.pull(2, Point::new(51.0, 2.0), MarkLine::Arrow, false), MarkLine::Arrow);
        assert_eq!(arrow.middle, None);
        assert_eq!(arrow.pull(2, Point::new(40.0, 30.0), MarkLine::Arrow, false), MarkLine::Bent);
        assert_eq!(arrow.middle, Some(Point::new(40.0, 30.0)));
        assert_eq!(Point::from(arrow.handles(MarkLine::Bent)[2].position), Point::new(40.0, 30.0));
        assert_eq!(arrow.pull(2, Point::new(50.0, 1.0), MarkLine::Bent, false), MarkLine::Arrow);
        assert_eq!(arrow.middle, None);
    }

    #[test]
    fn a_bend_goes_along_with_the_ends() {
        let mut arrow = Arrow { middle: Some(Point::new(40.0, 30.0)), ..arrow(100.0, 0.0) };
        assert_eq!(arrow.pull(1, Point::new(0.0, 200.0), MarkLine::Bent, false), MarkLine::Bent);
        assert_eq!((arrow.to, arrow.middle), (Point::new(0.0, 200.0), Some(Point::new(-60.0, 80.0))));
        arrow.pull(0, Point::new(0.0, 100.0), MarkLine::Bent, false);
        assert_eq!((arrow.from, arrow.middle), (Point::new(0.0, 100.0), Some(Point::new(-30.0, 140.0))));
    }

    #[test]
    fn the_ends_never_meet() {
        let mut arrow = arrow(100.0, 0.0);
        arrow.pull(1, Point::new(0.0, 1.0), MarkLine::Arrow, false);
        assert_eq!(arrow.to, Point::new(0.0, 4.0));
        arrow.pull(0, Point::new(0.0, 4.0), MarkLine::Arrow, false);
        assert_eq!(arrow.from, Point::new(4.0, 4.0));
    }
}
