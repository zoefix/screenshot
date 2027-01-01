//! The part of a movie that is kept, and what becomes of its times.

use std::ops::RangeInclusive;

use crate::trouble::Trouble;

/// Times are counted in units of 100 ns, as everywhere in Windows.
pub const SECOND: i64 = 10_000_000;

/// Nothing shorter than this is a movie.
const SHORTEST: i64 = SECOND / 20;

/// Nobody understands anything beyond that, and the sound could not follow.
const SPEEDS: RangeInclusive<f64> = 0.25..=4.0;

pub fn seconds(time: i64) -> f64 {
    time as f64 / SECOND as f64
}

pub fn time(seconds: f64) -> i64 {
    (seconds * SECOND as f64).round() as i64
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Span {
    /// In the movie as it is.
    pub start: i64,
    pub end: i64,
    pub speed: f64,
}

impl Span {
    /// `length` is that of the whole movie. Without a beginning and an end all of it is kept.
    pub fn new(start: Option<f64>, end: Option<f64>, speed: f64, length: i64) -> Result<Self, Trouble> {
        let nonsense = [start, end].into_iter().flatten().any(|second| !second.is_finite());
        if nonsense || !SPEEDS.contains(&speed) {
            return Err(Trouble::new("no movie can be cut like that"));
        }
        let start = start.map_or(0, time).clamp(0, length.max(0));
        let end = end.map_or(length, time).clamp(start, length.max(start));
        if end - start < SHORTEST {
            return Err(Trouble::new("nothing is left of the movie"));
        }
        Ok(Self { start, end, speed })
    }

    /// Of the result.
    pub fn length(&self) -> i64 {
        self.place(self.end)
    }

    /// When something is to be seen in the result. What began before the span is there from its beginning.
    pub fn place(&self, time: i64) -> i64 {
        ((time - self.start).max(0) as f64 / self.speed).round() as i64
    }

    /// The same part of the movie, only shorter.
    pub fn part(&self, start: i64, end: i64) -> Self {
        Self { start, end, ..*self }
    }
}

/// Hands on those of the pictures that come one after the other that belong to a span, with their times in the result.
/// The picture that is to be seen when the span begins may have come long before that: a screen on which nothing
/// changes has hardly any pictures.
#[derive(Debug)]
pub struct Cut<P> {
    span: Span,
    /// The last picture from before the span.
    before: Option<P>,
    /// The first one within it, as long as the one from before it is on its way.
    after: Option<(P, i64)>,
    has_begun: bool,
    is_over: bool,
}

impl<P> Cut<P> {
    pub fn new(span: Span) -> Self {
        Self { span, before: None, after: None, has_begun: false, is_over: false }
    }

    /// `pull` gets the next picture of the movie. Nothing comes after the end of the span.
    pub fn next(
        &mut self,
        mut pull: impl FnMut() -> Result<Option<(P, i64)>, Trouble>,
    ) -> Result<Option<(P, i64)>, Trouble> {
        if self.after.is_some() || self.is_over {
            return Ok(self.after.take());
        }
        loop {
            let Some((picture, time)) = pull()?.filter(|(_, time)| *time < self.span.end) else {
                self.is_over = true;
                return Ok(self.before.take().map(|picture| (picture, 0)));
            };
            if self.has_begun {
                return Ok(Some((picture, self.span.place(time))));
            }
            if time <= self.span.start {
                self.before = Some(picture);
                continue;
            }
            self.has_begun = true;
            let Some(before) = self.before.take() else { return Ok(Some((picture, 0))) };
            self.after = Some((picture, self.span.place(time)));
            return Ok(Some((before, 0)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LENGTH: i64 = 10 * SECOND;

    fn cut(span: Span, times: &[i64]) -> Vec<(i64, i64)> {
        let mut pictures = times.iter().map(|time| (*time, *time));
        let mut cut = Cut::new(span);
        std::iter::from_fn(|| cut.next(|| Ok(pictures.next())).unwrap()).collect()
    }

    #[test]
    fn without_wishes_all_of_it_is_kept() {
        let span = Span::new(None, None, 1.0, LENGTH).unwrap();
        assert_eq!((span.start, span.end, span.length()), (0, LENGTH, LENGTH));
        assert_eq!(Span::new(Some(-3.0), Some(99.0), 1.0, LENGTH).unwrap(), span);
    }

    #[test]
    fn a_faster_movie_is_shorter() {
        let span = Span::new(Some(2.0), Some(6.0), 2.0, LENGTH).unwrap();
        assert_eq!(span.length(), 2 * SECOND);
        assert_eq!((span.place(SECOND), span.place(2 * SECOND), span.place(5 * SECOND)), (0, 0, 3 * SECOND / 2));
        assert_eq!(Span::new(None, None, 0.25, LENGTH).unwrap().length(), 4 * LENGTH);
    }

    #[test]
    fn nonsense_is_refused() {
        for (start, end, speed) in [
            (Some(5.0), Some(5.01), 1.0),
            (Some(6.0), Some(5.0), 1.0),
            (Some(10.0), None, 1.0),
            (Some(f64::NAN), None, 1.0),
            (None, Some(f64::INFINITY), 1.0),
            (None, None, 0.0),
            (None, None, f64::NAN),
            (None, None, 5.0),
        ] {
            assert!(Span::new(start, end, speed, LENGTH).is_err(), "{start:?} {end:?} {speed}");
        }
        assert!(Span::new(None, None, 1.0, 0).is_err());
    }

    #[test]
    fn begins_with_the_picture_that_was_there() {
        let span = Span::new(Some(3.0), Some(6.0), 1.0, LENGTH).unwrap();
        let times = [0, SECOND, 4 * SECOND, 5 * SECOND, 6 * SECOND, 7 * SECOND];
        assert_eq!(cut(span, &times), [(SECOND, 0), (4 * SECOND, SECOND), (5 * SECOND, 2 * SECOND)]);
        // Nothing has changed in the whole span.
        assert_eq!(cut(span, &[0, SECOND, 8 * SECOND]), [(SECOND, 0)]);
        assert_eq!(cut(span, &[0]), [(0, 0)]);
        assert!(cut(span, &[]).is_empty());
    }

    #[test]
    fn the_first_picture_is_there_at_once() {
        let whole = Span::new(None, None, 1.0, LENGTH).unwrap();
        assert_eq!(cut(whole, &[500, 1000]), [(500, 0), (1000, 1000)]);
        assert_eq!(cut(whole, &[0, 1000]), [(0, 0), (1000, 1000)]);
        // One that comes just when the span begins takes the place of the one before.
        let span = Span::new(Some(1.0), None, 1.0, LENGTH).unwrap();
        assert_eq!(cut(span, &[0, SECOND, SECOND + 7]), [(SECOND, 0), (SECOND + 7, 7)]);
    }

    #[test]
    fn what_goes_wrong_is_handed_on() {
        let mut cut = Cut::<()>::new(Span::new(None, None, 1.0, LENGTH).unwrap());
        assert_eq!(cut.next(|| Err(Trouble::Unwanted)), Err(Trouble::Unwanted));
    }
}
