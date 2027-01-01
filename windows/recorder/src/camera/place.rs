//! Where the window of the camera is and how large. Lengths and places are in points of the desktop, y growing down.

use screenshot_settings::CameraCorner;

/// The diameter.
pub const SMALLEST: f64 = 80.0;
pub const LARGEST: f64 = 400.0;
const USUAL_MARGIN: f64 = 24.0;
/// From this distance an edge pulls the window to its place.
const PULL: f64 = 44.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

impl Point {
    pub fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// The recorded area. The window never leaves it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Room {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

impl Room {
    fn shorter_side(&self) -> f64 {
        (self.right - self.left).min(self.bottom - self.top)
    }

    /// Small areas have small margins, or nothing would be left of them.
    fn margin(&self) -> f64 {
        USUAL_MARGIN.min((self.shorter_side() * 0.08).round())
    }

    fn fitting(&self, size: f64) -> f64 {
        let largest = (self.shorter_side() - 2.0 * self.margin()).max(16.0);
        size.clamp(SMALLEST.min(largest), LARGEST.min(largest)).round()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    pub room: Room,
    pub size: f64,
    pub origin: Point,
}

impl Place {
    /// Next to the edges of a corner, as large as was asked for or as there is room.
    pub fn new(room: Room, size: f64, corner: CameraCorner) -> Self {
        let mut place = Self { room, size: room.fitting(size), origin: Point::new(0.0, 0.0) };
        place.rest(corner);
        place
    }

    /// The corner that is the nearest.
    pub fn corner(&self) -> CameraCorner {
        let (x, y) = (self.origin.x + self.size / 2.0, self.origin.y + self.size / 2.0);
        let is_left = x < (self.room.left + self.room.right) / 2.0;
        let is_above = y < (self.room.top + self.room.bottom) / 2.0;
        match (is_left, is_above) {
            (true, true) => CameraCorner::TopLeft,
            (false, true) => CameraCorner::TopRight,
            (true, false) => CameraCorner::BottomLeft,
            (false, false) => CameraCorner::BottomRight,
        }
    }

    pub fn rest(&mut self, corner: CameraCorner) {
        let (across, down) = self.resting();
        let is_left = matches!(corner, CameraCorner::TopLeft | CameraCorner::BottomLeft);
        let is_above = matches!(corner, CameraCorner::TopLeft | CameraCorner::TopRight);
        self.origin = Point::new(if is_left { across.0 } else { across.1 }, if is_above { down.0 } else { down.1 });
    }

    /// Follows the pointer, but never leaves the area.
    pub fn move_to(&mut self, point: Point) {
        let Room { left, top, right, bottom } = self.room;
        let within = |value: f64, from: f64, to: f64| value.min(to - self.size).max(from);
        self.origin = Point::new(within(point.x, left, right), within(point.y, top, bottom));
    }

    /// Where it comes to rest when it is let go: next to an edge or in a corner if one is near, otherwise where it is.
    pub fn settle(&mut self) {
        let pulled = |value: f64, (first, last): (f64, f64)| {
            let nearest = if (value - first).abs() <= (value - last).abs() { first } else { last };
            if (value - nearest).abs() <= PULL { nearest } else { value }
        };
        let (across, down) = self.resting();
        self.origin = Point::new(pulled(self.origin.x, across), pulled(self.origin.y, down));
    }

    /// Grows and shrinks where it is. Next to an edge it stays there.
    pub fn resize(&mut self, wanted: f64) {
        let before = *self;
        self.size = self.room.fitting(wanted);
        let shift = (before.size - self.size) / 2.0;
        let place = |value: f64, old: (f64, f64), new: (f64, f64)| {
            if (value - old.0).abs() < 1.0 {
                new.0
            } else if (value - old.1).abs() < 1.0 {
                new.1
            } else {
                value + shift
            }
        };
        let (old, new) = (before.resting(), self.resting());
        self.move_to(Point::new(place(before.origin.x, old.0, new.0), place(before.origin.y, old.1, new.1)));
    }

    /// The outermost places at which it may rest: across, and down.
    fn resting(&self) -> ((f64, f64), (f64, f64)) {
        let margin = self.room.margin();
        let places = |start: f64, end: f64| (start + margin, (end - margin - self.size).max(start + margin));
        (places(self.room.left, self.room.right), places(self.room.top, self.room.bottom))
    }
}

/// Where the hand has been a moment ago.
#[derive(Debug, Default)]
pub struct Trail(Vec<(f64, Point)>);

impl Trail {
    /// The time is in seconds.
    pub fn note(&mut self, time: f64, point: Point) {
        if self.0.len() > 5 {
            self.0.remove(0);
        }
        self.0.push((time, point));
    }

    /// In points per second, and nothing when the hand has stopped before letting go.
    pub fn velocity(&self, time: f64) -> Point {
        let mut recent = self.0.iter().filter(|(then, _)| time - then < 0.09);
        let still = Point::new(0.0, 0.0);
        let (Some((from, first)), Some((to, last))) = (recent.next(), recent.next_back()) else { return still };
        let seconds = to - from;
        if seconds <= 0.01 {
            return still;
        }
        let speed = |way: f64| (way / seconds).clamp(-3000.0, 3000.0);
        Point::new(speed(last.x - first.x), speed(last.y - first.y))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOM: Room = Room { left: 100.0, top: 50.0, right: 1100.0, bottom: 650.0 };

    #[test]
    fn rests_next_to_the_edges() {
        let origin = |corner| Place::new(ROOM, 144.0, corner).origin;
        assert_eq!(origin(CameraCorner::TopLeft), Point::new(124.0, 74.0));
        assert_eq!(origin(CameraCorner::TopRight), Point::new(932.0, 74.0));
        assert_eq!(origin(CameraCorner::BottomLeft), Point::new(124.0, 482.0));
        assert_eq!(origin(CameraCorner::BottomRight), Point::new(932.0, 482.0));
        for corner in
            [CameraCorner::TopLeft, CameraCorner::TopRight, CameraCorner::BottomLeft, CameraCorner::BottomRight]
        {
            assert_eq!(Place::new(ROOM, 144.0, corner).corner(), corner);
        }
    }

    #[test]
    fn small_areas_have_room_for_a_small_one() {
        let room = Room { left: 0.0, top: 0.0, right: 300.0, bottom: 100.0 };
        let place = Place::new(room, 400.0, CameraCorner::BottomRight);
        assert_eq!((place.size, place.origin), (84.0, Point::new(208.0, 8.0)));
        let tiny = Room { left: 0.0, top: 0.0, right: 20.0, bottom: 20.0 };
        assert_eq!(Place::new(tiny, 144.0, CameraCorner::TopLeft).size, 16.0);
        assert_eq!((Place::new(ROOM, 10.0, CameraCorner::TopLeft).size, SMALLEST), (80.0, 80.0));
    }

    #[test]
    fn edges_pull_from_nearby() {
        let mut place = Place::new(ROOM, 100.0, CameraCorner::TopLeft);
        place.move_to(Point::new(160.0, 300.0));
        place.settle();
        assert_eq!(place.origin, Point::new(124.0, 300.0));
        place.move_to(Point::new(500.0, 300.0));
        place.settle();
        assert_eq!(place.origin, Point::new(500.0, 300.0));
        place.move_to(Point::new(5000.0, -300.0));
        assert_eq!(place.origin, Point::new(1000.0, 50.0));
        place.settle();
        assert_eq!((place.origin, place.corner()), (Point::new(976.0, 74.0), CameraCorner::TopRight));
    }

    #[test]
    fn grows_where_it_is() {
        let mut place = Place::new(ROOM, 100.0, CameraCorner::BottomRight);
        place.resize(200.0);
        assert_eq!((place.size, place.origin), (200.0, Point::new(876.0, 426.0)));
        place.move_to(Point::new(400.0, 300.0));
        place.resize(100.0);
        assert_eq!(place.origin, Point::new(450.0, 350.0));
        place.resize(10_000.0);
        assert_eq!(place.size, LARGEST);
    }

    #[test]
    fn a_hand_that_stops_throws_nothing() {
        let mut trail = Trail::default();
        assert_eq!(trail.velocity(0.0), Point::new(0.0, 0.0));
        for index in 0..10 {
            trail.note(f64::from(index) * 0.01, Point::new(f64::from(index) * 10.0, 0.0));
        }
        let speed = trail.velocity(0.1);
        assert!((speed.x - 1000.0).abs() < 1e-6 && speed.y == 0.0);
        assert_eq!(trail.velocity(0.5), Point::new(0.0, 0.0));
    }
}
