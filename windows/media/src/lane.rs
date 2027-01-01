//! Keeps a sound without gaps. An encoder puts one stretch right behind the other, whatever their times are, so
//! everything after a gap would come too early.

use crate::clock::SECOND;
use crate::failure::Outcome;
use crate::plan::{Moment, RATE};

/// In moments: a thousandth of a second. Whoever counts times in another way may be off by a little.
const TOLERANCE: i64 = 48;

/// A long silence comes in pieces.
static SILENCE: [Moment; 4800] = [[0.0; 2]; 4800];

/// Gets sound that goes right behind what it got before.
pub type Write<'a> = dyn FnMut(&[Moment]) -> Outcome<()> + 'a;

#[derive(Debug, Default)]
pub struct Lane {
    /// How many moments of sound or silence there are.
    count: i64,
}

impl Lane {
    /// A sound that begins at `time`. Silence comes before it if something is missing, and where something is already,
    /// there is no room for more.
    pub fn add(&mut self, sound: &[Moment], time: i64, write: &mut Write<'_>) -> Outcome<()> {
        let early = self.count - moments(time);
        if early < -TOLERANCE {
            self.fill(time, write)?;
        }
        let skipped = if early > TOLERANCE { early as usize } else { 0 };
        let Some(rest) = sound.get(skipped..).filter(|rest| !rest.is_empty()) else { return Ok(()) };
        self.count += rest.len() as i64;
        write(rest)
    }

    /// Silence, as far as nothing is there yet.
    pub fn fill(&mut self, time: i64, write: &mut Write<'_>) -> Outcome<()> {
        let mut missing = (moments(time) - self.count).max(0) as usize;
        while missing > 0 {
            let piece = &SILENCE[..missing.min(SILENCE.len())];
            self.count += piece.len() as i64;
            write(piece)?;
            missing -= piece.len();
        }
        Ok(())
    }
}

/// How many moments fit into a time.
pub fn moments(time: i64) -> i64 {
    ((i128::from(time) * i128::from(RATE) + i128::from(SECOND / 2)).div_euclid(i128::from(SECOND))) as i64
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::clock::MILLISECOND;

    /// Adds sounds of ten milliseconds at these times, in milliseconds. Returns what comes out: the value of each
    /// moment.
    fn heard(times: &[i64]) -> Vec<f32> {
        let (mut lane, mut all) = (Lane::default(), Vec::new());
        for (value, time) in (1_u8..).zip(times) {
            let mut write = |sound: &[Moment]| {
                all.extend(sound.iter().map(|moment| moment[0]));
                Ok(())
            };
            lane.add(&[[f32::from(value); 2]; 480], time * MILLISECOND, &mut write).unwrap();
        }
        all
    }

    #[test]
    fn times_become_moments() {
        assert_eq!((moments(SECOND), moments(SECOND / 100), moments(-SECOND)), (48_000, 480, -48_000));
        // 208.3 units of the clock are a moment.
        assert_eq!((moments(104), moments(105), moments(-105)), (0, 1, -1));
    }

    #[test]
    fn sounds_follow_each_other() {
        let all = heard(&[0, 10, 20]);
        assert!(all.len() == 1440 && all[479] == 1.0 && all[480] == 2.0 && all[960] == 3.0);
    }

    #[test]
    fn silence_fills_gaps() {
        let all = heard(&[5, 1015]);
        assert_eq!(all.len(), 1025 * 48);
        assert!(all[..240].iter().all(|value| *value == 0.0) && all[240] == 1.0);
        assert!(all[720..1015 * 48].iter().all(|value| *value == 0.0) && all[1015 * 48] == 2.0);
    }

    #[test]
    fn there_is_no_room_for_the_past() {
        let all = heard(&[0, 10, 5, 15, 0]);
        // Of the third there is nothing left, and of the fourth one half.
        assert_eq!(all.len(), 25 * 48);
        assert!(all[960..].iter().all(|value| *value == 4.0));
    }

    #[test]
    fn a_little_off_does_not_matter() {
        let (mut lane, mut count) = (Lane::default(), 0);
        for index in 0..100 {
            let time = index * 10 * MILLISECOND + if index % 2 == 0 { 3000 } else { -3000 };
            let mut write = |sound: &[Moment]| {
                count += sound.len();
                Ok(())
            };
            lane.add(&SILENCE[..480], time, &mut write).unwrap();
        }
        assert_eq!(count, 48_000);
    }
}
