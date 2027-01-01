//! The way of something that a spring pulls to its place.

use std::f64::consts::TAU;

use super::place::Point;

/// Seconds for one swing, and how much is taken from it. With 1 nothing would swing at all.
const RESPONSE: f64 = 0.32;
const DAMPING: f64 = 0.82;
/// After this time nobody sees it move any more, in seconds.
pub const DURATION: f64 = 0.6;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spring {
    pub start: Point,
    pub end: Point,
    /// What it still has from the hand that let it go, in points per second.
    pub velocity: Point,
}

impl Spring {
    /// Where it is so many seconds after the beginning.
    pub fn at(&self, time: f64) -> Point {
        if time >= DURATION {
            return self.end;
        }
        let rate = TAU / RESPONSE;
        let (decay, swing) = (DAMPING * rate, rate * (1.0 - DAMPING * DAMPING).sqrt());
        let place = |start: f64, end: f64, velocity: f64| {
            let way = start - end;
            let (sine, cosine) = (swing * time).sin_cos();
            end + (-decay * time).exp() * (way * cosine + (velocity + decay * way) / swing * sine)
        };
        Point::new(place(self.start.x, self.end.x, self.velocity.x), place(self.start.y, self.end.y, self.velocity.y))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_spring_ends_where_it_should() {
        let (start, end) = (Point::new(0.0, 100.0), Point::new(200.0, 100.0));
        let spring = Spring { start, end, velocity: Point::new(0.0, 0.0) };
        assert_eq!((spring.at(0.0), spring.at(DURATION)), (start, end));
        assert!((spring.at(DURATION - 0.001).x - 200.0).abs() < 1.0);
        let halfway = spring.at(0.1);
        assert!(halfway.x > 20.0 && halfway.x < 200.0 && halfway.y == 100.0);
    }

    #[test]
    fn a_throw_goes_on_for_a_moment() {
        let place = Point::new(0.0, 0.0);
        let spring = Spring { start: place, end: place, velocity: Point::new(1000.0, 0.0) };
        assert!(spring.at(0.03).x > 10.0);
        assert!((spring.at(0.5).x).abs() < 2.0);
    }
}
