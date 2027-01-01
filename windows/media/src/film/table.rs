//! Every sample of a track, and where the file has it. This is all that stays in memory of a movie while it is
//! recorded.

use super::notes::Notes;
use super::piece::Sample;

/// Two hours have half a million pictures and twice as many stretches of sound, so each of them gets only a few bytes.
#[derive(Debug, Default)]
pub struct Table {
    samples: Notes,
    /// The duration of the last one. Most have the same as the one before.
    usual: u32,
    runs: Notes,
    /// Where the last run begins.
    last: u64,
    count: u64,
    length: u64,
}

impl Table {
    /// Samples that follow each other in the file, from `place` on. The place grows each time.
    pub fn add(&mut self, place: u64, samples: &[Sample]) {
        if samples.is_empty() {
            return;
        }
        self.runs.add(place - self.last);
        self.runs.add(samples.len() as u64);
        self.last = place;
        self.count += samples.len() as u64;
        for Sample { duration, size, is_key } in samples.iter().copied() {
            let is_usual = duration == self.usual;
            self.samples.add(u64::from(size) << 2 | u64::from(is_key) << 1 | u64::from(is_usual));
            if !is_usual {
                self.samples.add(duration.into());
                self.usual = duration;
            }
            self.length += u64::from(duration);
        }
    }

    /// How many samples there are.
    pub fn count(&self) -> u64 {
        self.count
    }

    /// Of all samples together, in units of the track.
    pub fn length(&self) -> u64 {
        self.length
    }

    pub fn samples(&self) -> impl Iterator<Item = Sample> {
        let (mut numbers, mut duration) = (self.samples.numbers(), 0);
        std::iter::from_fn(move || {
            let number = numbers.next()?;
            if number & 1 == 0 {
                duration = numbers.next()? as u32;
            }
            Some(Sample { duration, size: (number >> 2) as u32, is_key: number & 2 != 0 })
        })
    }

    /// Where each run begins, and how many samples it has.
    pub fn runs(&self) -> impl Iterator<Item = (u64, u32)> {
        let (mut numbers, mut place) = (self.runs.numbers(), 0);
        std::iter::from_fn(move || {
            place += numbers.next()?;
            Some((place, numbers.next()? as u32))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn samples_come_back_as_they_were() {
        let sample = |duration, size, is_key| Sample { duration, size, is_key };
        let first = [sample(1500, 120_000, true), sample(1500, 900, false), sample(1501, 0, false)];
        let second = [sample(0, u32::MAX, false), sample(u32::MAX, 1, true)];
        let mut table = Table::default();
        table.add(700, &first);
        table.add(800, &[]);
        table.add(5_000_000_000, &second);
        assert!(table.samples().eq(first.into_iter().chain(second)));
        assert!(table.runs().eq([(700, 3), (5_000_000_000, 2)]));
        assert_eq!((table.count(), table.length()), (5, 4501 + u64::from(u32::MAX)));
    }
}
