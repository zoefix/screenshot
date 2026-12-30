//! Magnifiers.

use kurbo::{Point, Rect, Vec2};

use crate::geometry::{MarkArea, bounded, square};
use crate::path::ellipse;
use crate::picture::MarkCommand;
use crate::selection::{MarkDirection, MarkHandle};
use crate::style::WHITE;

/// The width of the white ring around a magnifier, in points.
const RING: f64 = 3.0;

/// The limits of the radius. A smaller magnifier would show next to nothing.
pub(crate) const SMALLEST: f64 = 8.0;
const LARGEST: f64 = 10_000.0;

/// A round window that shows what lies under it enlarged.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Lens {
    pub center: Point,
    /// Of everything, the ring included.
    pub radius: f64,
}

impl Lens {
    /// Around a center, with its edge at another point if that is possible.
    pub(crate) fn new(center: Point, edge: Point) -> Self {
        Self { center, radius: bounded(center.distance(edge), SMALLEST, LARGEST, SMALLEST) }
    }

    pub(crate) fn area(&self) -> Rect {
        square(self.center, 2.0 * self.radius)
    }

    pub(crate) fn handle(&self) -> MarkHandle {
        let position = self.center + Vec2::new(self.radius, 0.0);
        MarkHandle { index: 0, position: position.into(), direction: MarkDirection::Right }
    }

    pub(crate) fn commands(&self, zoom: f64) -> Vec<MarkCommand> {
        let shown = 2.0 * (self.radius - RING);
        let (from, to) = (square(self.center, shown / zoom), square(self.center, shown));
        vec![
            MarkCommand::fill(ellipse(self.area()), WHITE, true),
            MarkCommand::Magnify { from: MarkArea::exactly(from), to: MarkArea::exactly(to) },
        ]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shows_what_lies_under_it_inside_of_a_ring() {
        let lens = Lens::new(Point::new(100.0, 50.0), Point::new(100.0, 93.0));
        let commands = lens.commands(2.5);
        let [MarkCommand::Fill { path, color: WHITE, shadow: true, .. }, MarkCommand::Magnify { from, to }] =
            &commands[..]
        else {
            panic!("{commands:?}")
        };
        assert_eq!(path.bounds(), Rect::new(57.0, 7.0, 143.0, 93.0));
        assert_eq!(*to, MarkArea { x: 60.0, y: 10.0, width: 80.0, height: 80.0 });
        assert_eq!(*from, MarkArea { x: 84.0, y: 34.0, width: 32.0, height: 32.0 });
    }

    #[test]
    fn has_its_only_handle_on_the_right() {
        let lens = Lens::new(Point::new(10.0, 10.0), Point::new(-20.0, 50.0));
        assert_eq!(lens.radius, 50.0);
        assert_eq!(Point::from(lens.handle().position), Point::new(60.0, 10.0));
        assert_eq!(lens.area(), Rect::new(-40.0, -40.0, 60.0, 60.0));
    }

    #[test]
    fn is_neither_too_small_nor_too_large() {
        let radius = |x: f64| Lens::new(Point::ZERO, Point::new(x, 0.0)).radius;
        assert_eq!((radius(0.0), radius(20.0), radius(1e9)), (SMALLEST, 20.0, LARGEST));
    }
}
