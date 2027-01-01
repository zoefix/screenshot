//! Fewer pictures than a movie has.

use crate::span::SECOND;
use crate::trouble::Trouble;

/// Pictures never come at exactly even distances, so one that is as much too early as this share of the distance is in
/// time.
const SLACK: f64 = 0.2;

/// Leaves out pictures that come too fast after each other. What is to be seen in the end never gets lost: if nothing
/// newer comes, the last of them appears as soon as there is time for it.
#[derive(Debug)]
pub struct Pace<P> {
    /// From one picture to the next.
    distance: f64,
    /// Nothing is to be seen from here on.
    end: i64,
    /// When the next one may appear.
    due: f64,
    /// One that has come already, but was not handed on yet.
    waiting: Option<(P, i64)>,
}

impl<P> Pace<P> {
    /// `rate` is how many of them there may be in a second, and `end` the length of the result.
    pub fn new(rate: u32, end: i64) -> Self {
        Self { distance: SECOND as f64 / f64::from(rate.max(1)), end, due: f64::NEG_INFINITY, waiting: None }
    }

    /// `pull` gets the next picture with its time.
    pub fn next(
        &mut self,
        mut pull: impl FnMut() -> Result<Option<(P, i64)>, Trouble>,
    ) -> Result<Option<(P, i64)>, Trouble> {
        loop {
            let next = match self.waiting.take() {
                Some(waiting) => Some(waiting),
                None => pull()?,
            };
            let Some((picture, time)) = next else { return Ok(None) };
            let slack = self.distance * SLACK;
            if time as f64 >= self.due - slack {
                return Ok(self.keep(picture, time));
            }
            self.waiting = pull()?;
            // A newer one takes its place.
            if self.waiting.as_ref().is_some_and(|(_, next)| *next as f64 <= self.due + slack) {
                continue;
            }
            return Ok(self.keep(picture, self.due.round() as i64));
        }
    }

    fn keep(&mut self, picture: P, time: i64) -> Option<(P, i64)> {
        // The beat goes on, unless there was nothing for a while.
        let beat = if time as f64 - self.due > self.distance / 2.0 { time as f64 } else { self.due };
        self.due = beat + self.distance;
        (time < self.end).then_some((picture, time))
    }
}

/// Brings pictures that come at any time into an even rhythm, for animations. One that stays for several beats is a
/// single picture that is to be seen for longer.
#[derive(Debug)]
pub struct Beats {
    rate: f64,
    /// The beat at which the picture that is waiting appears.
    shown: Option<i64>,
}

impl Beats {
    pub fn new(rate: u32) -> Self {
        Self { rate: f64::from(rate.max(1)), shown: None }
    }

    /// How long the picture before this one is to be seen, in milliseconds. Nothing when this one takes its place at
    /// once.
    pub fn next(&mut self, time: i64) -> Option<u32> {
        let beat = ((self.beats(time) - 0.01).ceil() as i64).max(0);
        let Some(shown) = self.shown else {
            // The first picture is there from the beginning.
            self.shown = Some(0);
            return None;
        };
        if beat <= shown {
            return None;
        }
        self.shown = Some(beat);
        Some(self.milliseconds(shown, beat))
    }

    /// The same for the last picture.
    pub fn last(&self, end: i64) -> u32 {
        let shown = self.shown.unwrap_or(0);
        self.milliseconds(shown, (self.beats(end).round() as i64).max(shown + 1)).max(1)
    }

    fn beats(&self, time: i64) -> f64 {
        time as f64 / SECOND as f64 * self.rate
    }

    /// Counted from the beginning each time, so that nothing adds up.
    fn milliseconds(&self, first: i64, second: i64) -> u32 {
        let at = |beat: i64| (beat as f64 * 1000.0 / self.rate).round() as i64;
        (at(second) - at(first)).clamp(0, u32::MAX.into()) as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A sixtieth of a second.
    const SHORT: i64 = SECOND / 60;

    fn paced(rate: u32, end: i64, times: impl IntoIterator<Item = i64>) -> Vec<(i64, i64)> {
        let mut pictures = times.into_iter().map(|time| (time, time));
        let mut pace = Pace::new(rate, end);
        std::iter::from_fn(|| pace.next(|| Ok(pictures.next())).unwrap()).collect()
    }

    #[test]
    fn every_second_picture_is_enough_for_half_the_rate() {
        let kept = paced(30, SECOND, (0..60).map(|index| index * SHORT));
        let expected: Vec<(i64, i64)> = (0..30).map(|index| (2 * index * SHORT, 2 * index * SHORT)).collect();
        assert_eq!(kept, expected);
    }

    #[test]
    fn nothing_is_left_out_where_there_is_time_for_everything() {
        // A little early and a little late, as from a screen.
        let times: Vec<i64> = (0..60).map(|index| index * SHORT + [0, 20_000, -20_000][index as usize % 3]).collect();
        let kept = paced(60, 2 * SECOND, times.iter().copied());
        assert_eq!(kept, times.iter().map(|time| (*time, *time)).collect::<Vec<_>>());
    }

    #[test]
    fn what_is_seen_in_the_end_never_gets_lost() {
        // Somebody types one last letter, and nothing happens for a long time.
        let (last, later) = (3 * SHORT, 5 * SECOND);
        let kept = paced(30, 9 * SECOND, [0, SHORT, 2 * SHORT, last, later]);
        let times: Vec<i64> = kept.iter().map(|(picture, _)| *picture).collect();
        assert_eq!(times, [0, 2 * SHORT, last, later]);
        // It comes as soon as there is time for it.
        assert!((kept[2].1 - 4 * SHORT).abs() < 1000, "{kept:?}");
        assert_eq!(kept[3].1, later);
    }

    #[test]
    fn nothing_appears_after_the_end() {
        let kept = paced(10, SECOND / 20, [0, SHORT]);
        assert_eq!(kept, [(0, 0)]);
        assert!(paced(10, SECOND, []).is_empty());
    }

    fn lengths(rate: u32, times: &[i64], end: i64) -> Vec<u32> {
        let mut beats = Beats::new(rate);
        let mut lengths: Vec<u32> = times.iter().filter_map(|time| beats.next(*time)).collect();
        lengths.push(beats.last(end));
        lengths
    }

    #[test]
    fn animations_have_an_even_rhythm() {
        let times: Vec<i64> = (0..60).map(|index| index * SHORT).collect();
        let found = lengths(15, &times, SECOND);
        // The last one gets a beat of its own, or nobody would see how it ends.
        assert_eq!((found.len(), found.iter().sum::<u32>()), (16, 1067));
        assert!(found.iter().all(|length| [66, 67].contains(length)), "{found:?}");
    }

    #[test]
    fn a_picture_that_stays_is_one_picture() {
        assert_eq!(lengths(10, &[0, 3 * SECOND], 4 * SECOND), [3000, 1000]);
        // Only the last one of those that come at once is to be seen.
        assert_eq!(lengths(10, &[0, SECOND, SECOND + 5, SECOND + 9], 2 * SECOND), [1000, 1000]);
        assert_eq!(lengths(10, &[], SECOND / 100), [100]);
    }
}
