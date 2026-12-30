//! Divides the time of the pictures among the frames of a file.

/// Counts in the units of a format. How long a frame is to be seen follows from where the next one begins, so errors
/// from rounding never add up. Browsers show frames that are too short for a tenth of a second, so there are none; a
/// picture without enough time of its own is left out, and the next one appears in its place.
#[derive(Debug)]
pub(super) struct Clock {
    /// Milliseconds in a unit.
    unit: u64,
    /// The shortest time of a frame, in units.
    least: u64,
    /// The end of all pictures so far, in milliseconds.
    end: u64,
    /// The end of the pictures that are part of the frames so far, in milliseconds.
    covered: u64,
    /// Where the last frame begins, in units.
    begin: Option<u64>,
}

impl Clock {
    pub(super) fn new(unit: u64, least: u64) -> Self {
        Self { unit, least, end: 0, covered: 0, begin: None }
    }

    /// A picture comes that is to stay for some milliseconds.
    pub(super) fn add(&mut self, milliseconds: u32) {
        self.end += u64::from(milliseconds);
    }

    /// The last picture needs no frame, because it looks like the last one.
    pub(super) fn hold(&mut self) {
        self.covered = self.end;
    }

    /// Where a frame for the last picture would begin. There is none when it would be too short.
    pub(super) fn start(&self) -> Option<u64> {
        let Some(begin) = self.begin else { return Some(0) };
        let start = self.round(self.covered).max(begin + self.least);
        (self.time_from(start) >= self.least).then_some(start)
    }

    /// How much time is left for frames that begin at `start` or later.
    pub(super) fn time_from(&self, start: u64) -> u64 {
        self.round(self.end).saturating_sub(start)
    }

    /// Begins a frame for the last picture. Returns how long the one before is to be seen, if there is one.
    pub(super) fn begin(&mut self, start: u64) -> Option<u64> {
        self.covered = self.end;
        self.begin.replace(start).map(|begin| start - begin)
    }

    /// How long the last frame is to be seen when nothing follows.
    pub(super) fn rest(&self) -> Option<u64> {
        self.begin.map(|begin| self.time_from(begin).max(self.least))
    }

    fn round(&self, milliseconds: u64) -> u64 {
        (milliseconds + self.unit / 2) / self.unit
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The time of every frame when all pictures differ, or when only some of them do.
    fn frames(unit: u64, least: u64, pictures: &[(u32, bool)]) -> Vec<u64> {
        let mut clock = Clock::new(unit, least);
        let mut frames = Vec::new();
        for &(milliseconds, is_new) in pictures {
            clock.add(milliseconds);
            if !is_new {
                clock.hold();
            } else if let Some(start) = clock.start() {
                frames.extend(clock.begin(start));
            }
        }
        frames.extend(clock.rest());
        frames
    }

    #[test]
    fn rounding_errors_never_add_up() {
        let times = frames(10, 2, &[(67, true); 100]);
        assert_eq!(times.iter().sum::<u64>(), 670);
        assert!(times.iter().all(|time| [6, 7].contains(time)));
        assert_eq!(frames(1, 11, &[(33, true), (34, true), (33, true)]), [33, 34, 33]);
    }

    #[test]
    fn pictures_that_are_too_short_make_room_for_the_next() {
        // 60 pictures a second are too many for hundredths of a second.
        let pictures: Vec<_> = (0..60).map(|index| (if index % 3 == 1 { 16 } else { 17 }, true)).collect();
        let times = frames(10, 2, &pictures);
        assert_eq!(times.iter().sum::<u64>(), 100);
        assert!(times.iter().all(|time| *time >= 2), "{times:?}");
        assert!(times.len() >= 35, "{times:?}");
        // One that comes back again and again gets its time in the end.
        assert_eq!(frames(10, 2, &[(100, true), (10, true), (10, true), (100, false)]), [10, 12]);
    }

    #[test]
    fn pictures_that_look_the_same_only_take_time() {
        assert_eq!(frames(10, 2, &[(40, true), (40, false), (40, false), (100, true)]), [12, 10]);
        assert!(frames(1, 11, &[(5, false), (5, false)]).is_empty(), "there is no frame without a picture");
    }

    #[test]
    fn the_first_and_the_last_frame_are_long_enough() {
        assert_eq!(frames(10, 2, &[(0, true)]), [2]);
        assert_eq!(frames(10, 2, &[(4, true), (500, true)]), [2, 48]);
        // Nobody would see the last one.
        assert_eq!(frames(10, 2, &[(500, true), (10, true)]), [51]);
    }
}
