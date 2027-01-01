//! Chooses among the pictures of a display those that a movie with fewer of them needs.

use screenshot_media::clock::{MILLISECOND, SECOND};

/// After this time at the latest, the newest picture that has come is what the screen shows.
const SETTLED: i64 = 100 * MILLISECOND;

#[derive(Debug)]
pub struct Pace {
    /// From one picture of the movie to the next.
    interval: i64,
    /// Half of the time from one picture of the display to the next. A picture that comes earlier than it should by
    /// less is closer than the one after it.
    slack: i64,
    next: Option<i64>,
    /// When the movie was asked for, until it has its first picture.
    asked: Option<i64>,
}

impl Pace {
    /// Both are pictures in a second: those of the movie, and those of the display.
    pub fn new(rate: u32, refresh_rate: u32) -> Self {
        let slack = SECOND / i64::from(refresh_rate.max(1)) / 2;
        Self { interval: SECOND / i64::from(rate.max(1)), slack, next: None, asked: None }
    }

    /// The movie is to show the screen from this time on. What it showed before is still on its way, such as the last
    /// second of the countdown.
    pub fn begin(&mut self, time: i64) {
        self.asked = Some(time);
    }

    /// Whether the picture of this time belongs into the movie.
    pub fn takes(&mut self, time: i64) -> bool {
        if self.asked.is_some_and(|asked| time < asked) {
            return false;
        }
        self.asked = None;
        let next = self.next.unwrap_or(time);
        if time + self.slack < next {
            return false;
        }
        // After a break it begins anew instead of making up for what is missing.
        let is_late = time - next > self.interval;
        self.next = Some(if is_late { time } else { next } + self.interval);
        true
    }

    /// When there is room for the next picture.
    pub fn due(&self) -> i64 {
        self.asked.map_or(self.next.unwrap_or(i64::MIN), |asked| asked + SETTLED)
    }

    /// The next picture belongs into the movie, whenever it comes.
    pub fn restart(&mut self) {
        self.next = None;
    }
}

/// How far apart the system is to deliver the pictures of a display. It counts from one refresh to the next, so a
/// little less than so many of them means exactly that.
pub fn distance(rate: u32, refresh_rate: u32) -> i64 {
    let refresh = SECOND / i64::from(refresh_rate.max(1));
    refresh * i64::from(refresh_rate / rate.max(1)).max(1) - refresh / 4
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How many of the pictures of ten seconds are taken, and the longest time between two of them, in milliseconds.
    fn taken(rate: u32, refresh_rate: u32) -> (usize, i64) {
        let mut pace = Pace::new(rate, refresh_rate);
        let times = (0..i64::from(refresh_rate) * 10).map(|index| index * SECOND / i64::from(refresh_rate));
        let taken: Vec<i64> = times.filter(|time| pace.takes(*time)).collect();
        let longest = taken.windows(2).map(|pair| pair[1] - pair[0]).max().unwrap_or(0);
        (taken.len(), longest / MILLISECOND)
    }

    #[test]
    fn takes_as_many_as_there_should_be() {
        assert_eq!(taken(60, 60), (600, 16));
        assert_eq!(taken(60, 144), (600, 20));
        assert_eq!(taken(30, 144), (300, 34));
        assert_eq!(taken(60, 50), (500, 20));
    }

    #[test]
    fn begins_with_what_the_screen_shows_by_then() {
        let mut pace = Pace::new(60, 60);
        pace.begin(SECOND);
        assert!(!pace.takes(SECOND - MILLISECOND));
        assert!(pace.takes(SECOND + MILLISECOND));
        // Nothing new comes from a screen that does not change.
        pace.begin(5 * SECOND);
        assert!(!pace.takes(4 * SECOND));
        assert_eq!(pace.due(), 5 * SECOND + SETTLED);
        assert!(pace.takes(pace.due()));
        assert!(pace.due() > 5 * SECOND + SETTLED);
    }

    #[test]
    fn begins_anew_after_a_break() {
        let mut pace = Pace::new(60, 60);
        assert!(pace.takes(0));
        assert!(!pace.takes(SECOND / 200));
        assert!(pace.takes(5 * SECOND));
        assert!(!pace.takes(5 * SECOND + SECOND / 200));
        pace.restart();
        assert!(pace.takes(5 * SECOND + SECOND / 200));
        assert_eq!(pace.due(), 5 * SECOND + SECOND / 200 + SECOND / 60);
    }

    #[test]
    fn the_system_leaves_out_what_nobody_needs() {
        // Every second one of 144, and every one of 60.
        assert_eq!(distance(60, 144) / 1000, 121);
        assert_eq!(distance(60, 60) / 1000, 125);
        assert_eq!(distance(30, 60) / 1000, 291);
        assert_eq!(distance(120, 60), distance(60, 60));
    }
}
