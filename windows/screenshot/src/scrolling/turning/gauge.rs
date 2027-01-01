//! Compares what was asked of a page with what it has done. Most pages move as far as the wheel says, but some go
//! further and some less far, and some only move by whole lines. Lengths are points.

/// The height of a line of text, or a little more.
pub const LINE: f64 = 20.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Gauge {
    /// How far the page moves for each point that is asked of it.
    pub factor: f64,
    /// Nobody has compared anything yet.
    pub is_untested: bool,
    /// Since the page was at rest for the last time.
    pub asked: f64,
    /// The page has gone less far than it should. That may be its habit, or it was only slow. The next time will tell.
    suspicion: Option<f64>,
    /// Pixels in each point.
    scale: f64,
    /// Where the page is in the long image, in pixels. None before the first picture.
    position: Option<u32>,
    /// Where it was at rest.
    origin: u32,
}

impl Gauge {
    pub fn new(scale: f64) -> Self {
        Self { factor: 1.0, is_untested: true, asked: 0.0, suspicion: None, scale, position: None, origin: 0 }
    }

    pub fn pixels(&self, points: f64) -> f64 {
        points * self.scale
    }

    pub fn has_position(&self) -> bool {
        self.position.is_some()
    }

    /// Since the page was at rest for the last time. Less than nothing if it went back.
    pub fn moved(&self) -> f64 {
        (f64::from(self.position.unwrap_or(self.origin)) - f64::from(self.origin)) / self.scale
    }

    /// How far the page still has to go for what was asked of it, or less than nothing if it has gone further than
    /// that.
    pub fn ahead(&self) -> f64 {
        self.factor * self.asked - self.moved()
    }

    pub fn ask(&mut self, points: f64) {
        self.asked += points;
    }

    /// Returns whether the page has moved on since the last picture.
    pub fn see(&mut self, position: u32) -> bool {
        match self.position.replace(position) {
            Some(last) => position > last,
            None => {
                self.origin = position;
                false
            }
        }
    }

    /// Everything that was asked for has come by now, or never will.
    pub fn rest(&mut self) {
        self.asked = 0.0;
        self.origin = self.position.unwrap_or(0);
    }

    /// The same for a page that has moved and was left alone for a while, which is the time to find out how far it
    /// goes.
    pub fn compare(&mut self) {
        let moved = self.moved();
        if moved <= 0.0 || self.asked <= 0.0 {
            return;
        }
        let (found, wanted) = (moved / self.asked, self.factor * self.asked);
        let is_first = std::mem::replace(&mut self.is_untested, false);
        if moved >= 0.8 * wanted - LINE && moved <= 1.1 * wanted + 4.0 {
            // Of a short way nobody can tell that it was too short.
            if moved >= 0.8 * wanted {
                self.suspicion = None;
            }
            // In a slow program a little may still be missing. As long as nothing speaks against it, that goes on to
            // count.
            if !is_first {
                self.rest();
            }
            return;
        }
        // To go further than it should is dangerous, so that counts at once. To go less far has to happen twice.
        let is_habit = self.suspicion.is_some_and(|before| (found / before - 1.0).abs() < 0.3);
        if moved > wanted || is_habit {
            self.factor = if (found - 1.0).abs() <= 0.2 { 1.0 } else { found.clamp(0.25, 8.0) };
            self.suspicion = None;
        } else {
            self.suspicion = Some(found);
        }
        self.rest();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCALE: f64 = 2.0;

    #[test]
    fn finds_out_how_far_a_page_goes() {
        for (points, factor) in [(30, 1.0), (28, 1.0), (15, 1.0), (33, 1.0), (90, 3.0), (600, 8.0)] {
            let mut gauge = Gauge::new(SCALE);
            assert!(!gauge.see(0));
            gauge.ask(30.0);
            assert!(gauge.see(points * 2) && gauge.moved() == f64::from(points));
            gauge.compare();
            assert!(gauge.factor == factor && !gauge.is_untested, "{points} points are a factor of {}", gauge.factor);
        }
    }

    /// A program that did nothing for a moment looks the same as one that goes less far.
    #[test]
    fn only_what_happens_twice_is_a_habit() {
        let (mut gauge, mut position) = (Gauge::new(SCALE), 0);
        gauge.see(0);
        let mut go = |points: u32| {
            gauge.ask(200.0);
            position += points * 2;
            gauge.see(position);
            gauge.compare();
            gauge.factor
        };
        assert_eq!(go(40), 1.0);
        assert_eq!(go(200), 1.0);
        assert_eq!(go(40), 1.0, "it went the whole way in between");
        assert_eq!(go(44), 0.25, "that is as little as it believes");
        // It has never been like that. Now it goes further than it was asked to, and nobody waits for that to happen
        // twice.
        assert_eq!(go(200), 1.0);
    }

    #[test]
    fn nothing_is_learnt_from_a_page_that_stands() {
        let mut gauge = Gauge::new(SCALE);
        gauge.see(500);
        gauge.ask(30.0);
        assert!(!gauge.see(500));
        gauge.compare();
        assert!(gauge.is_untested && gauge.factor == 1.0 && gauge.asked == 30.0, "it may still be on its way");
    }

    #[test]
    fn knows_how_much_is_still_on_its_way() {
        let mut gauge = Gauge::new(SCALE);
        assert!(!gauge.has_position());
        gauge.see(100);
        gauge.ask(50.0);
        gauge.see(140);
        assert!(gauge.has_position() && gauge.moved() == 20.0 && gauge.ahead() == 30.0);
        gauge.rest();
        assert_eq!((gauge.moved(), gauge.ahead()), (0.0, 0.0));
        gauge.see(120);
        assert_eq!(gauge.moved(), -10.0, "the user went back");
    }
}
