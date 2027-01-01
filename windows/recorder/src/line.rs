//! Keeps a sound in step with the pictures, whatever its device does: gaps, late starts, and clocks that run a little
//! faster or slower than that of the computer.

use screenshot_media::clock::SECOND;
use screenshot_media::{Moment, RATE};

/// A sound that stays behind the pictures by more than this has probably come to its end, such as that of a microphone
/// that was unplugged, in moments. Then silence follows until a moment ago.
const PATIENCE: i64 = 3 * RATE as i64;
const MOMENT_AGO: i64 = RATE as i64;
/// How fast the average follows the differences between what a sound says about its time and where it is.
const SMOOTHING: f64 = 1.0 / 32.0;
/// From this on, one moment after the other is put in or left out, in moments: half a thousandth of a second.
const NOTICEABLE: f64 = 24.0;
/// How long a sound takes to vanish where a gap begins, and to come back, in moments.
const FADE: usize = 48;

/// Gets sound that follows what it got before, and its place in the movie.
pub type Write<'a> = dyn FnMut(&[Moment], i64) + 'a;

#[derive(Debug)]
pub struct Line {
    /// More than this is a gap, and less a clock that is not exact, in moments.
    tolerance: i64,
    /// Where the next moment goes.
    end: i64,
    /// By how much the sound comes too early where it is, on average.
    drift: f64,
    last: Moment,
    /// What is handed on, if it is not the sound itself.
    buffer: Vec<Moment>,
}

impl Line {
    /// `tolerance` is how exact the times of the sound are, on the clock.
    pub fn new(tolerance: i64) -> Self {
        Self { tolerance: place(tolerance), end: 0, drift: 0.0, last: [0.0; 2], buffer: Vec::new() }
    }

    /// A sound that begins at this time of the movie.
    pub fn add(&mut self, sound: &[Moment], time: i64, write: &mut Write<'_>) {
        let missing = place(time) - self.end;
        if missing.abs() > self.tolerance {
            self.drift = 0.0;
            self.silence(missing, write);
            // Where something is already, there is no room for more.
            let skipped = usize::try_from(-missing).unwrap_or(0);
            let Some(rest) = sound.get(skipped..) else { return };
            self.buffer.clear();
            self.buffer.extend_from_slice(rest);
            for (index, moment) in self.buffer.iter_mut().take(FADE).enumerate() {
                *moment = moment.map(|value| value * index as f32 / FADE as f32);
            }
            return self.hand_on(write);
        }
        self.drift += (missing as f64 - self.drift) * SMOOTHING;
        if self.drift.abs() > NOTICEABLE && sound.len() > 2 {
            // Nobody hears that it is longer or shorter by a single moment.
            let change = self.drift.signum();
            self.drift -= change;
            stretch(sound, sound.len().saturating_add_signed(change as isize), &mut self.buffer);
            return self.hand_on(write);
        }
        self.note(sound, write);
    }

    /// Goes on with silence if the sound has fallen far behind. `length` is that of the movie by now.
    pub fn catch_up(&mut self, length: i64, write: &mut Write<'_>) {
        let missing = place(length) - self.end;
        if missing > PATIENCE {
            self.drift = 0.0;
            self.silence(missing - MOMENT_AGO, write);
        }
    }

    fn silence(&mut self, mut count: i64, write: &mut Write<'_>) {
        while count > 0 {
            let piece = count.min(RATE.into()) as usize;
            self.buffer.clear();
            self.buffer.resize(piece, [0.0; 2]);
            // Otherwise a sound that stops in the middle of a wave would crack.
            let last = self.last;
            for (index, moment) in self.buffer.iter_mut().take(FADE).enumerate() {
                *moment = last.map(|value| value * (1.0 - (index + 1) as f32 / FADE as f32));
            }
            self.hand_on(write);
            count -= piece as i64;
        }
    }

    /// Passes on what is in the buffer.
    fn hand_on(&mut self, write: &mut Write<'_>) {
        let buffer = std::mem::take(&mut self.buffer);
        self.note(&buffer, write);
        self.buffer = buffer;
    }

    fn note(&mut self, sound: &[Moment], write: &mut Write<'_>) {
        let Some(last) = sound.last() else { return };
        write(sound, time(self.end));
        self.last = *last;
        self.end += sound.len() as i64;
    }
}

/// The same sound with another number of moments. The first and the last one stay as they are.
fn stretch(sound: &[Moment], count: usize, target: &mut Vec<Moment>) {
    let step = (sound.len() - 1) as f64 / (count - 1) as f64;
    target.clear();
    target.extend((0..count).map(|index| {
        let place = index as f64 * step;
        let first = (place as usize).min(sound.len() - 2);
        let share = (place - first as f64) as f32;
        let (before, after) = (sound[first], sound[first + 1]);
        [0, 1].map(|side| before[side] + (after[side] - before[side]) * share)
    }));
}

/// From a time of the movie to the moment that is heard then.
fn place(time: i64) -> i64 {
    (time * i64::from(RATE) + SECOND / 2).div_euclid(SECOND)
}

fn time(place: i64) -> i64 {
    place * SECOND / i64::from(RATE)
}

#[cfg(test)]
mod tests {
    use screenshot_media::clock::MILLISECOND;

    use super::*;

    /// What a movie gets to hear.
    #[derive(Default)]
    struct Heard(Vec<Moment>);

    impl Heard {
        fn write(&mut self) -> impl FnMut(&[Moment], i64) {
            move |sound, time| {
                // Everything follows what was there before.
                assert_eq!(place(time), self.0.len() as i64);
                self.0.extend_from_slice(sound);
            }
        }
    }

    const LOUD: [Moment; 480] = [[0.5, -0.5]; 480];

    #[test]
    fn places_and_times_belong_together() {
        assert!((0..100_000).step_by(7).all(|index| place(time(index)) == index));
        assert_eq!((place(SECOND), place(-SECOND)), (48_000, -48_000));
    }

    #[test]
    fn a_steady_sound_stays_as_it_is() {
        let (mut line, mut heard) = (Line::new(5 * MILLISECOND), Heard::default());
        for index in 0..200 {
            // Their times are a little off, now in one direction and then in the other.
            let time = index * 10 * MILLISECOND + if index % 2 == 0 { 2000 } else { -2000 };
            line.add(&LOUD, time.max(0), &mut heard.write());
        }
        assert_eq!(heard.0.len(), 96_000);
        assert!(heard.0.iter().all(|moment| *moment == LOUD[0]));
    }

    #[test]
    fn silence_fills_a_gap() {
        let (mut line, mut heard) = (Line::new(5 * MILLISECOND), Heard::default());
        line.add(&LOUD, 20 * MILLISECOND, &mut heard.write());
        line.add(&LOUD, 40 * MILLISECOND, &mut heard.write());
        assert_eq!(heard.0.len(), 50 * 48);
        let loudness = |place: usize| heard.0[place][0];
        assert!(loudness(500) == 0.0 && loudness(960) == 0.0 && loudness(1100) == 0.5);
        // It vanishes and comes back within a thousandth of a second.
        assert!((0.2..0.3).contains(&loudness(1440 + 23)) && loudness(1500) == 0.0);
        assert!((0.2..0.3).contains(&loudness(1920 + 24)) && loudness(1920 + 48) == 0.5);
    }

    #[test]
    fn there_is_no_room_for_the_past() {
        let (mut line, mut heard) = (Line::new(5 * MILLISECOND), Heard::default());
        line.add(&LOUD, 0, &mut heard.write());
        line.add(&LOUD, 10 * MILLISECOND, &mut heard.write());
        line.add(&LOUD, 0, &mut heard.write());
        assert_eq!(heard.0.len(), 960);
        line.add(&LOUD, 14 * MILLISECOND, &mut heard.write());
        assert_eq!(heard.0.len(), 960 + 4 * 48);
    }

    #[test]
    fn clocks_may_run_at_different_speeds() {
        // The sound card says 480 moments in the time of 481 or 479.5, for a minute.
        for (length, longest) in [(481.0, 3), (479.5, 3)] {
            let (mut line, mut heard) = (Line::new(5 * MILLISECOND), Heard::default());
            let mut worst = 0;
            for index in 0..6000 {
                let time = (f64::from(index) * length / f64::from(RATE) * SECOND as f64) as i64;
                line.add(&LOUD, time, &mut heard.write());
                worst = worst.max((place(time) + 480 - heard.0.len() as i64).abs());
            }
            assert!(worst < longest * 48, "{worst} moments with {length}");
            assert!(heard.0.iter().all(|moment| *moment == LOUD[0]));
        }
    }

    #[test]
    fn whoever_has_fallen_silent_does_not_hold_up_the_movie() {
        let (mut line, mut heard) = (Line::new(20 * MILLISECOND), Heard::default());
        line.add(&LOUD, 0, &mut heard.write());
        line.catch_up(3 * SECOND, &mut heard.write());
        assert_eq!(heard.0.len(), 480);
        line.catch_up(4 * SECOND, &mut heard.write());
        assert_eq!(heard.0.len(), 3 * 48_000);
        line.add(&LOUD, 5 * SECOND, &mut heard.write());
        assert_eq!(heard.0.len(), 5 * 48_000 + 480);
    }

    #[test]
    fn stretched_sounds_keep_their_shape() {
        let wave = |count: usize| -> Vec<Moment> {
            (0..count).map(|index| [(index as f32 / (count - 1) as f32 * 6.0).sin(); 2]).collect()
        };
        for count in [479, 481] {
            let mut target = Vec::new();
            stretch(&wave(480), count, &mut target);
            let pairs = target.iter().zip(wave(count));
            assert!(target.len() == count && pairs.clone().all(|(one, other)| (one[0] - other[0]).abs() < 0.001));
        }
    }
}
