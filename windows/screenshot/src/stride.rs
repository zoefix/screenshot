//! The steps that the arrow keys make with the pointer.

use std::time::{Duration, Instant};

use crate::geometry::Point;

/// By then a step has arrived or is lost.
const SOON: Duration = Duration::from_millis(500);

/// The last one. Windows loses one in some thousands that follow another one closely, and the pointer is back where it began.
#[derive(Debug, Clone, Copy)]
pub struct Stride {
    from: Point,
    to: Point,
    begun: Instant,
}

impl Stride {
    pub fn new(from: Point, to: Point, begun: Instant) -> Self {
        Self { from, to, begun }
    }

    /// Where it should have led, if it was lost.
    pub fn lost(&self, pointer: Point, now: Instant) -> Option<Point> {
        let is_recent = now.saturating_duration_since(self.begun) < SOON;
        (is_recent && pointer == self.from).then_some(self.to)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lost_step_is_made_again() {
        let (from, to, begun) = (Point::new(40, 20), Point::new(50, 20), Instant::now());
        let stride = Stride::new(from, to, begun);
        assert_eq!(stride.lost(from, begun), Some(to));
        // It has arrived, or the user has taken the mouse.
        assert_eq!(stride.lost(to, begun), None);
        assert_eq!(stride.lost(Point::new(41, 20), begun), None);
        // By now the user may have gone back.
        assert_eq!(stride.lost(from, begun + SOON), None);
    }
}
