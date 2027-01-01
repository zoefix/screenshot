//! Where a pinned image is and how large, on monitors that come and go.

use crate::geometry::{Area, Point, Size};

/// The shorter side never gets smaller than this, in points, unless the image is smaller itself.
const SMALLEST: f64 = 48.0;
const LARGEST: f64 = 6.0;
/// As much of it always stays on a monitor, across and down, in points.
const GRIP: f64 = 32.0;

/// What matters of a monitor here. Lengths are pixels of the desktop.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Screen {
    /// Stays the same as long as the monitor is there.
    pub id: usize,
    pub place: Area,
    /// Pixels per point.
    pub scale: f64,
}

/// A pinned image on its monitor. One point of the image is a point of the monitor at 100 %, however many pixels both
/// have.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pose {
    /// Of the image, in points.
    size: (f64, f64),
    zoom: f64,
    screen: Screen,
    /// More exactly than in pixels, or many small steps would lead somewhere else.
    left: f64,
    top: f64,
}

impl Pose {
    /// An image with so many pixels, of which `scale` make a point, at 100 %.
    pub fn new(pixels: (u32, u32), scale: f64, origin: Point, screen: Screen) -> Self {
        let size = (f64::from(pixels.0) / scale, f64::from(pixels.1) / scale);
        Self { size, zoom: 1.0, screen, left: origin.x.into(), top: origin.y.into() }
    }

    pub fn size(&self) -> (f64, f64) {
        self.size
    }

    pub fn zoom(&self) -> f64 {
        self.zoom
    }

    pub fn screen(&self) -> Screen {
        self.screen
    }

    /// Pixels of the monitor for a point of the image.
    pub fn ratio(&self) -> f64 {
        self.zoom * self.screen.scale
    }

    /// On the desktop.
    pub fn place(&self) -> Area {
        let side = |points: f64| ((points * self.ratio()).round() as i32).max(1);
        let origin = Point::new(self.left.round() as i32, self.top.round() as i32);
        Area::new(origin, Size { width: side(self.size.0), height: side(self.size.1) })
    }

    fn middle(&self) -> (f64, f64) {
        let ratio = self.ratio() / 2.0;
        (self.left + self.size.0 * ratio, self.top + self.size.1 * ratio)
    }

    pub fn middle_pixel(&self) -> Point {
        let (x, y) = self.middle();
        Point::new(x as i32, y as i32)
    }

    pub fn move_by(&mut self, dx: i32, dy: i32) {
        self.left += f64::from(dx);
        self.top += f64::from(dy);
    }

    /// Whatever is at a point of the desktop stays there. Without a point on the image that is its middle.
    fn grow(&mut self, factor: f64, around: Option<Point>) {
        let around = around.filter(|&point| self.place().contains(point));
        let (x, y) = around.map_or_else(|| self.middle(), |point| (point.x.into(), point.y.into()));
        self.left = x - (x - self.left) * factor;
        self.top = y - (y - self.top) * factor;
    }

    /// Returns whether that has changed anything.
    pub fn zoom_to(&mut self, wanted: f64, around: Option<Point>) -> bool {
        let smallest = (SMALLEST / self.size.0.min(self.size.1)).min(1.0);
        let next = wanted.clamp(smallest, LARGEST);
        // As sharp as it was, and not nearly.
        let next = if (next - 1.0).abs() < 1e-6 { 1.0 } else { next };
        if (next / self.zoom - 1.0).abs() < 1e-6 {
            return false;
        }
        self.grow(next / self.zoom, around);
        self.zoom = next;
        true
    }

    /// It is on another monitor from now on, and looks as large there as before.
    pub fn enter(&mut self, screen: Screen, around: Option<Point>) {
        if screen.scale != self.screen.scale {
            self.grow(screen.scale / self.screen.scale, around);
        }
        self.screen = screen;
    }

    /// The monitors have changed. It stays at its place on its own one, or comes to the nearest.
    pub fn follow(&mut self, screens: &[Screen]) {
        if let Some(&now) = screens.iter().find(|screen| screen.id == self.screen.id) {
            let (before, factor) = (self.screen, now.scale / self.screen.scale);
            let along = |at: f64, from: i32, to: i32| f64::from(to) + (at - f64::from(from)) * factor;
            self.left = along(self.left, before.place.left, now.place.left);
            self.top = along(self.top, before.place.top, now.place.top);
            self.screen = now;
        } else if let Some(&now) = nearest(screens, self.middle_pixel()) {
            self.enter(now, None);
            if !self.is_visible(&now) {
                let inside = self.place().kept_within(now.place);
                (self.left, self.top) = (inside.left.into(), inside.top.into());
            }
        }
        self.stay_visible(screens);
    }

    fn grip(&self, screen: &Screen) -> (i32, i32) {
        let (place, grip) = (self.place(), (GRIP * screen.scale).round() as i32);
        (grip.min(place.width()), grip.min(place.height()))
    }

    fn is_visible(&self, screen: &Screen) -> bool {
        let (across, down) = self.grip(screen);
        let shared = screen.place.shared_with(self.place());
        shared.is_some_and(|shared| shared.width() >= across && shared.height() >= down)
    }

    /// Comes back as far as it has to for somebody to find it.
    pub fn stay_visible(&mut self, screens: &[Screen]) {
        if screens.iter().any(|screen| self.is_visible(screen)) {
            return;
        }
        let Some(screen) = nearest(screens, self.middle_pixel()) else { return };
        let (place, bounds, (across, down)) = (self.place(), screen.place, self.grip(screen));
        let along = |at: i32, length: i32, low: i32, high: i32, grip: i32| {
            at.min(high - grip).max(low + grip - length)
        };
        self.left = along(place.left, place.width(), bounds.left, bounds.right, across).into();
        self.top = along(place.top, place.height(), bounds.top, bounds.bottom, down).into();
    }
}

/// The monitor with a point of the desktop, or the one that is not far from it.
pub fn nearest(screens: &[Screen], point: Point) -> Option<&Screen> {
    let distance = |screen: &&Screen| {
        let Area { left, top, right, bottom } = screen.place;
        let outside = |at: i32, low: i32, high: i32| i64::from((low - at).max(at - (high - 1)).max(0));
        outside(point.x, left, right).pow(2) + outside(point.y, top, bottom).pow(2)
    };
    screens.iter().min_by_key(distance)
}

/// How many pixels are left of an image that is larger than `room` in the pixels of its monitor. None if it fits.
pub fn fitting(pixels: (u32, u32), scale: f64, room: Size, screen_scale: f64) -> Option<(u32, u32)> {
    let (width, height) = (f64::from(pixels.0), f64::from(pixels.1));
    let ratio = screen_scale / scale;
    let factor = (f64::from(room.width) / (width * ratio)).min(f64::from(room.height) / (height * ratio));
    // Rounded down, or the result would be too large once more.
    let side = |length: f64| ((length * factor + 1e-6).floor() as u32).max(1);
    (factor < 1.0).then(|| (side(width), side(height)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIRST: Screen = Screen { id: 1, place: Area { left: 0, top: 0, right: 1920, bottom: 1080 }, scale: 1.0 };
    const SECOND: Screen =
        Screen { id: 2, place: Area { left: 1920, top: 0, right: 5760, bottom: 2160 }, scale: 2.0 };
    const BOTH: [Screen; 2] = [FIRST, SECOND];

    fn area(left: i32, top: i32, right: i32, bottom: i32) -> Area {
        Area { left, top, right, bottom }
    }

    /// 400 by 300 points on the first monitor.
    fn pose() -> Pose {
        Pose::new((400, 300), 1.0, Point::new(100, 200), FIRST)
    }

    #[test]
    fn is_exactly_where_it_was() {
        assert_eq!(pose().place(), area(100, 200, 500, 500));
        let sharp = Pose::new((801, 333), 2.0, Point::new(2000, 10), SECOND);
        assert_eq!(sharp.place(), area(2000, 10, 2801, 343));
        let odd = Pose::new((1001, 777), 1.25, Point::new(-3, -9), Screen { scale: 1.25, ..FIRST });
        assert_eq!(odd.place(), area(-3, -9, 998, 768));
    }

    #[test]
    fn what_is_under_the_pointer_stays_there() {
        let mut pose = pose();
        assert!(pose.zoom_to(2.0, Some(Point::new(200, 350))));
        assert_eq!(pose.place(), area(0, 50, 800, 650));
        assert!(pose.zoom_to(1.0, Some(Point::new(200, 350))));
        assert_eq!(pose.place(), area(100, 200, 500, 500));
        // The pointer is somewhere else, so this happens around the middle.
        assert!(pose.zoom_to(0.5, Some(Point::new(0, 0))));
        assert_eq!(pose.place(), area(200, 275, 400, 425));
        assert!(!pose.zoom_to(0.5, None));
    }

    #[test]
    fn many_steps_lead_back_to_where_it_was() {
        let mut pose = pose();
        for factor in [1.1, 1.0 / 1.1] {
            for _ in 0..12 {
                pose.zoom_to(pose.zoom() * factor, Some(Point::new(333, 222)));
            }
        }
        assert_eq!((pose.zoom(), pose.place()), (1.0, area(100, 200, 500, 500)));
    }

    #[test]
    fn there_are_limits() {
        let mut pose = pose();
        pose.zoom_to(100.0, None);
        assert_eq!(pose.zoom(), 6.0);
        pose.zoom_to(0.0, None);
        assert_eq!(pose.place().height(), 48);
        // Tiny images keep their size.
        let mut tiny = Pose::new((20, 10), 1.0, Point::new(0, 0), FIRST);
        assert!(!tiny.zoom_to(0.5, None));
    }

    #[test]
    fn looks_as_large_on_every_monitor() {
        let mut pose = pose();
        pose.move_by(1700, 0);
        assert_eq!(pose.place(), area(1800, 200, 2200, 500));
        pose.enter(SECOND, Some(Point::new(1920, 300)));
        assert_eq!(pose.place(), area(1680, 100, 2480, 700));
        pose.enter(FIRST, Some(Point::new(1920, 300)));
        assert_eq!(pose.place(), area(1800, 200, 2200, 500));
    }

    #[test]
    fn follows_its_monitor() {
        let mut pose = Pose::new((800, 600), 2.0, Point::new(2920, 500), SECOND);
        // It is on the left now.
        let moved = Screen { place: area(-3840, 100, 0, 2260), ..SECOND };
        pose.follow(&[FIRST, moved]);
        assert_eq!((pose.place(), pose.screen()), (area(-2840, 600, -2040, 1200), moved));
        // And shows everything in another size.
        let small = Screen { place: area(-3840, 100, 0, 2260), scale: 1.0, ..SECOND };
        pose.follow(&[FIRST, small]);
        assert_eq!(pose.place(), area(-3340, 350, -2940, 650));
        // And is gone.
        pose.follow(&[FIRST]);
        assert_eq!((pose.place(), pose.screen()), (area(0, 350, 400, 650), FIRST));
        pose.follow(&[]);
        assert_eq!(pose.place(), area(0, 350, 400, 650), "there is no monitor at all for a moment");
    }

    #[test]
    fn nobody_can_lose_it() {
        for (dx, dy, expected) in [
            (-5000, 0, area(-368, 200, 32, 500)),
            (0, 1500, area(100, 1048, 500, 1348)),
            (0, -600, area(100, -268, 500, 32)),
            (-300, 0, area(-200, 200, 200, 500)),
        ] {
            let mut pose = pose();
            pose.move_by(dx, dy);
            pose.stay_visible(&BOTH);
            assert_eq!(pose.place(), expected, "{dx}, {dy}");
        }
        // Between two monitors it belongs to both.
        let mut pose = pose();
        pose.move_by(1600, 0);
        pose.stay_visible(&BOTH);
        assert_eq!(pose.place().left, 1700);
    }

    #[test]
    fn finds_the_nearest_monitor() {
        for (x, y, id) in [(5, 5, 1), (1919, 5, 1), (1920, 5, 2), (-50, 900, 1), (1900, 2000, 2), (9000, 9000, 2)] {
            assert_eq!(nearest(&BOTH, Point::new(x, y)).map(|screen| screen.id), Some(id), "{x}, {y}");
        }
        assert!(nearest(&[], Point::default()).is_none());
    }

    #[test]
    fn nothing_is_larger_than_the_monitor() {
        let room = Size { width: 1920, height: 1040 };
        assert_eq!(fitting((1920, 1040), 1.0, room, 1.0), None);
        assert_eq!(fitting((3840, 2080), 2.0, room, 1.0), None, "it has two pixels for each point");
        assert_eq!(fitting((1200, 10_400), 1.0, room, 1.0), Some((120, 1040)));
        assert_eq!(fitting((3840, 100), 1.0, room, 2.0), Some((960, 25)));
        let size = fitting((3000, 3000), 1.25, room, 1.5).unwrap();
        assert_eq!((size, fitting(size, 1.25, room, 1.5)), ((866, 866), None), "once is enough");
    }
}
