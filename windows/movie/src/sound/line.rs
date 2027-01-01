//! Puts pieces of a sound next to each other.

use std::collections::VecDeque;

use super::Moment;

/// A thousandth of a second. Decoders round the times of their pieces, and nobody hears that.
const SLACK: i64 = 48;

/// A sound without gaps, made of pieces that say when they begin. Where there is nothing it is silent, and what comes
/// twice counts once.
#[derive(Debug, Default)]
pub struct Line {
    /// Each with the number of its first moment. They follow each other, perhaps with something between them.
    pieces: VecDeque<(i64, Vec<Moment>)>,
    /// The number of the next moment that somebody is going to hear.
    place: i64,
    /// The one behind everything that is known.
    end: i64,
}

impl Line {
    /// `start` is the number of the first moment of the piece, counted from the beginning of the line. What comes
    /// before that is left out.
    pub fn add(&mut self, start: i64, piece: &[Moment]) {
        let start = if (start - self.end).abs() <= SLACK { self.end } else { start };
        let known = usize::try_from((self.end - start).max(0)).unwrap_or(usize::MAX);
        let Some(piece) = piece.get(known..).filter(|piece| !piece.is_empty()) else { return };
        let start = start.max(self.end);
        self.end = start + piece.len() as i64;
        self.pieces.push_back((start, piece.to_vec()));
    }

    /// Whether the next moments are known, and there are so many of them.
    pub fn has(&self, count: usize) -> bool {
        self.end - self.place >= count as i64
    }

    /// The next moments. Silence when there is nothing more.
    pub fn take(&mut self, sound: &mut [Moment]) {
        sound.fill([0.0; 2]);
        let end = self.place + sound.len() as i64;
        while let Some((start, piece)) = self.pieces.front() {
            let length = piece.len() as i64;
            let (from, to) = (self.place.max(*start), end.min(*start + length));
            if from < to {
                let source = &piece[(from - *start) as usize..(to - *start) as usize];
                sound[(from - self.place) as usize..][..source.len()].copy_from_slice(source);
            }
            if *start + length > end {
                break;
            }
            self.pieces.pop_front();
        }
        self.place = end;
        self.end = self.end.max(end);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn piece(level: f32, count: usize) -> Vec<Moment> {
        vec![[level, -level]; count]
    }

    fn levels(line: &mut Line, count: usize) -> Vec<f32> {
        let mut sound = vec![[9.0; 2]; count];
        line.take(&mut sound);
        sound.iter().map(|moment| moment[0]).collect()
    }

    #[test]
    fn gaps_are_silent() {
        let mut line = Line::default();
        line.add(100, &piece(0.5, 100));
        line.add(300, &piece(0.25, 100));
        assert!(line.has(400) && !line.has(401));
        let found = levels(&mut line, 250);
        assert!(found[..100].iter().all(|level| *level == 0.0) && found[100..200].iter().all(|level| *level == 0.5));
        let found = levels(&mut line, 250);
        assert!(found[..50].iter().all(|level| *level == 0.0) && found[50..150].iter().all(|level| *level == 0.25));
        assert!(found[150..].iter().all(|level| *level == 0.0));
        assert!(line.pieces.is_empty());
    }

    #[test]
    fn nothing_comes_twice_and_nothing_from_before() {
        let mut line = Line::default();
        line.add(-150, &piece(1.0, 250));
        line.add(20, &piece(0.5, 180));
        line.add(20, &piece(0.25, 10));
        let found = levels(&mut line, 250);
        assert!(found[..100].iter().all(|level| *level == 1.0) && found[100..200].iter().all(|level| *level == 0.5));
        assert!(found[200..].iter().all(|level| *level == 0.0));
        // Too late for anybody to hear it.
        line.add(0, &piece(1.0, 200));
        assert!(!line.has(1));
    }

    #[test]
    fn rounded_times_leave_no_gaps() {
        let mut line = Line::default();
        for index in 0..10 {
            line.add(index * 1024 + [0, 1, -1][index as usize % 3], &piece(0.5, 1024));
        }
        assert!(line.has(10 * 1024) && !line.has(10 * 1024 + 1));
        assert!(levels(&mut line, 10 * 1024).iter().all(|level| *level == 0.5));
    }

    /// A strange file may say that its sound goes on after hours.
    #[test]
    fn a_long_silence_takes_no_memory() {
        let mut line = Line::default();
        line.add(1 << 40, &piece(0.5, 10));
        assert!(line.has(1 << 39) && line.pieces.len() == 1);
        assert!(levels(&mut line, 100).iter().all(|level| *level == 0.0));
    }
}
