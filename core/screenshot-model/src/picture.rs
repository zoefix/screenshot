//! What there is to paint.

use kurbo::{BezPath, ParamCurveNearest, PathEl, Point, Rect, Shape};

use crate::geometry::{MarkArea, MarkPoint, enclosing};
use crate::style::{MarkAlignment, MarkRedaction};

/// Room for a shadow on every side, in points.
const SHADOW: f64 = 12.0;

/// How far the lines that stand in for a curve may be off, in points.
const FLATNESS: f64 = 0.1;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MarkStep {
    Move { to: MarkPoint },
    Line { to: MarkPoint },
    Curve { control1: MarkPoint, control2: MarkPoint, to: MarkPoint },
    Close,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct MarkPath {
    pub steps: Vec<MarkStep>,
    /// Where parts of the path overlap, an even number of them makes a hole. Otherwise there are no holes.
    pub even_odd: bool,
}

/// Something to paint, one after the other. Lengths are points, colors `0xRRGGBB`. With `multiply` a color darkens what
/// is below it, as ink does.
#[derive(Debug, Clone, PartialEq)]
pub enum MarkCommand {
    Fill {
        path: MarkPath,
        color: u32,
        opacity: f64,
        multiply: bool,
        shadow: bool,
    },
    Stroke {
        path: MarkPath,
        color: u32,
        opacity: f64,
        width: f64,
        /// Round ends. Otherwise they are cut straight. Corners are round either way.
        round: bool,
        multiply: bool,
        shadow: bool,
    },
    /// The first line begins at the top of the area. An area for a single line is as high as the line.
    Text {
        area: MarkArea,
        text: String,
        size: f64,
        color: u32,
        alignment: MarkAlignment,
        shadow: bool,
    },
    /// Replaces the pixels of the image for good.
    Redact {
        area: MarkArea,
        mode: MarkRedaction,
        /// 0 to 1.
        strength: f64,
        /// Belongs to the mark and never changes, so a redaction looks the same every time it is painted.
        seed: u64,
        /// Of a solid redaction.
        color: u32,
    },
    /// Shows a part of the image enlarged in an ellipse.
    Magnify {
        from: MarkArea,
        to: MarkArea,
    },
}

/// Marks are painted level by level, and the older ones of a level first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MarkLevel {
    Redaction,
    Highlight,
    Normal,
}

/// A mark as it is painted.
#[derive(Debug, Clone, PartialEq)]
pub struct MarkPicture {
    pub id: u64,
    /// Another one whenever the commands change, and only then. None is ever used twice.
    pub revision: u64,
    pub level: MarkLevel,
    /// Everything that is painted lies inside, shadows included. In whole points.
    pub area: MarkArea,
    pub commands: Vec<MarkCommand>,
}

/// Darkens the whole image except for the holes.
#[derive(Debug, Clone, PartialEq)]
pub struct MarkVeil {
    /// As that of a picture.
    pub revision: u64,
    /// Of black.
    pub opacity: f64,
    /// One for each spotlight. Where some of them overlap is a hole as well.
    pub holes: MarkPath,
}

impl MarkPath {
    pub(crate) fn contains(&self, at: Point) -> bool {
        self.curves().contains(at)
    }

    /// Whether the line of the path comes at least this close to a point.
    pub(crate) fn passes(&self, at: Point, distance: f64) -> bool {
        let mut lines = BezPath::new();
        kurbo::flatten(self.curves(), FLATNESS, |element| lines.push(element));
        lines.segments().any(|line| line.nearest(at, FLATNESS).distance_sq <= distance * distance)
    }

    /// The box around all points, also around those that only give the curves their direction.
    pub(crate) fn bounds(&self) -> Rect {
        let points = self.steps.iter().flat_map(|step| match *step {
            MarkStep::Move { to } | MarkStep::Line { to } => [Some(to), None, None],
            MarkStep::Curve { control1, control2, to } => [Some(control1), Some(control2), Some(to)],
            MarkStep::Close => [None; 3],
        });
        enclosing(points.flatten().map(Point::from))
    }

    fn curves(&self) -> BezPath {
        let element = |step: &MarkStep| match *step {
            MarkStep::Move { to } => PathEl::MoveTo(to.into()),
            MarkStep::Line { to } => PathEl::LineTo(to.into()),
            MarkStep::Curve { control1, control2, to } => PathEl::CurveTo(control1.into(), control2.into(), to.into()),
            MarkStep::Close => PathEl::ClosePath,
        };
        self.steps.iter().map(element).collect()
    }
}

impl MarkCommand {
    /// Fills a path with a color that hides everything below it.
    pub(crate) fn fill(path: MarkPath, color: u32, shadow: bool) -> Self {
        Self::Fill { path, color, opacity: 1.0, multiply: false, shadow }
    }

    /// Follows a path with a pen.
    pub(crate) fn line(path: MarkPath, color: u32, width: f64) -> Self {
        Self::Stroke { path, color, opacity: 1.0, width, round: true, multiply: false, shadow: true }
    }

    /// Everything the command may paint on.
    fn bounds(&self) -> Rect {
        let (bounds, shadow) = match self {
            Self::Fill { path, shadow, .. } => (path.bounds(), *shadow),
            Self::Stroke { path, width, shadow, .. } => (path.bounds().inflate(width / 2.0, width / 2.0), *shadow),
            // Accents and slanted letters reach a little beyond their lines.
            Self::Text { area, size, shadow, .. } => (Rect::from(*area).inflate(size / 4.0, size / 4.0), *shadow),
            Self::Redact { area, .. } => (Rect::from(*area), false),
            Self::Magnify { to, .. } => (Rect::from(*to), false),
        };
        if shadow { bounds.inflate(SHADOW, SHADOW) } else { bounds }
    }
}

impl MarkPicture {
    /// Nothing if there is nothing to paint.
    pub(crate) fn new(id: u64, revision: u64, level: MarkLevel, commands: Vec<MarkCommand>) -> Option<Self> {
        let bounds = commands.iter().map(MarkCommand::bounds).reduce(|all, one| all.union(one))?;
        let area = Rect::new(bounds.x0.floor(), bounds.y0.floor(), bounds.x1.ceil(), bounds.y1.ceil());
        Some(Self { id, revision, level, area: area.into(), commands })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(x: f64, y: f64) -> MarkPoint {
        MarkPoint { x, y }
    }

    /// A square from 10 to 30 whose right side bulges.
    fn bulging() -> MarkPath {
        let steps = vec![
            MarkStep::Move { to: point(10.0, 10.0) },
            MarkStep::Line { to: point(30.0, 10.0) },
            MarkStep::Curve { control1: point(40.0, 10.0), control2: point(40.0, 30.0), to: point(30.0, 30.0) },
            MarkStep::Line { to: point(10.0, 30.0) },
            MarkStep::Close,
        ];
        MarkPath { steps, even_odd: false }
    }

    #[test]
    fn knows_what_is_inside_and_what_is_near() {
        let path = bulging();
        // In its middle the curve has got as far as 37.5.
        for (x, y, inside) in [(20.0, 20.0, true), (37.0, 20.0, true), (38.0, 20.0, false), (9.0, 20.0, false)] {
            assert_eq!(path.contains(Point::new(x, y)), inside, "{x}, {y}");
        }
        assert!(path.passes(Point::new(10.0, 20.0), 0.5), "the side that only closes the path");
        assert!(path.passes(Point::new(39.0, 20.0), 1.7));
        assert!(!path.passes(Point::new(39.0, 20.0), 1.3));
        assert!(!path.passes(Point::new(20.0, 20.0), 9.0));

        let nothing = MarkPath::default();
        assert!(!nothing.contains(Point::ZERO) && !nothing.passes(Point::ZERO, 9.0));
    }

    #[test]
    fn a_picture_has_room_for_lines_and_shadows() {
        let area = |command| MarkPicture::new(1, 1, MarkLevel::Normal, vec![command]).unwrap().area;
        let fill = MarkCommand::fill(bulging(), 0, false);
        assert_eq!(area(fill), MarkArea { x: 10.0, y: 10.0, width: 30.0, height: 20.0 });
        let shaded = MarkCommand::fill(bulging(), 0, true);
        assert_eq!(area(shaded), MarkArea { x: -2.0, y: -2.0, width: 54.0, height: 44.0 });
        let line = MarkCommand::line(bulging(), 0, 5.0);
        assert_eq!(area(line), MarkArea { x: -5.0, y: -5.0, width: 60.0, height: 50.0 });
        assert_eq!(MarkPicture::new(1, 1, MarkLevel::Normal, Vec::new()), None);
    }
}
