//! How large something is going to be, from a few short parts of it.

use crate::span::{SECOND, Span};

/// Of the parts, in the time of the result. Movies have a picture that stands for itself every two seconds, and that is
/// what most of the bytes are for.
pub const MOVIE: i64 = 2 * SECOND;
pub const ANIMATION: i64 = SECOND / 5 * 4;

const COUNT: i64 = 3;

/// Parts that stand for all of a span, evenly spread. Nothing when it is so short that all of it may as well be made.
pub fn parts(span: &Span, length: i64) -> Option<Vec<Span>> {
    let whole = span.end - span.start;
    // The speed has to do with the result, and a span is about the movie.
    let length = (length as f64 * span.speed) as i64;
    let middle = |index: i64| span.start + whole * (2 * index + 1) / (2 * COUNT);
    (whole > length * COUNT / 2 * 3)
        .then(|| (0..COUNT).map(|index| middle(index) - length / 2).map(|at| span.part(at, at + length)).collect())
}

/// What one of the parts has become, in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sample {
    pub bytes: u64,
    /// Of its first picture, which comes only once in an animation and is often larger than all the others together.
    /// 0 for what has such pictures again and again.
    pub first: u64,
}

/// `length` is that of each part.
pub fn whole(span: &Span, length: i64, samples: &[Sample]) -> u64 {
    let count = samples.len().max(1) as f64;
    let first = samples.iter().map(|sample| sample.first as f64).sum::<f64>() / count;
    let rest = samples.iter().map(|sample| sample.bytes.saturating_sub(sample.first) as f64).sum::<f64>() / count;
    (first + rest * span.length() as f64 / length.max(1) as f64).round() as u64
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span(seconds: f64, speed: f64) -> Span {
        Span::new(Some(10.0), Some(10.0 + seconds), speed, 1000 * SECOND).unwrap()
    }

    #[test]
    fn a_short_movie_is_made_as_a_whole() {
        assert_eq!(parts(&span(8.9, 1.0), MOVIE), None);
        assert_eq!(parts(&span(17.0, 2.0), MOVIE), None);
        assert!(parts(&span(9.5, 1.0), MOVIE).is_some() && parts(&span(4.0, 1.0), ANIMATION).is_some());
    }

    #[test]
    fn the_parts_are_evenly_spread() {
        let parts = parts(&span(60.0, 1.0), MOVIE).unwrap();
        let places: Vec<(i64, i64)> = parts.iter().map(|part| (part.start / SECOND, part.end / SECOND)).collect();
        assert_eq!(places, [(19, 21), (39, 41), (59, 61)]);
        // Twice as fast, so twice as much of the movie is in each of them.
        let fast = self::parts(&span(60.0, 2.0), MOVIE).unwrap();
        assert!(fast.iter().all(|part| part.length() == MOVIE && part.speed == 2.0));
    }

    #[test]
    fn the_first_picture_counts_only_once() {
        let span = span(60.0, 1.0);
        let samples = [Sample { bytes: 1_100, first: 1_000 }; 3];
        assert_eq!(whole(&span, 2 * SECOND, &samples), 1_000 + 30 * 100);
        let samples = [100, 200, 300].map(|bytes| Sample { bytes, first: 0 });
        assert_eq!(whole(&span, 2 * SECOND, &samples), 30 * 200);
    }
}
