//! Makes a sound shorter or longer without changing its pitch. Pieces of it overlap, closer to each other or further
//! apart than they were, and each of them moves a little to where it continues the one before best (WSOLA).

use std::f64::consts::PI;
use std::mem;

use super::Moment;

/// Half of a piece, in moments: 21 ms. The first half of each piece fades in over the second half of the one before.
const HALF: usize = 1024;

/// How far a piece may move. Enough for a whole wave of the lowest voice, and for going on without a break at a quarter
/// of the speed.
const REACH: usize = 768;

/// The first look for the best place takes this many moments together.
const COARSE: usize = 4;

/// Numbers that the processor can work on at the same time.
const LANES: usize = 8;

/// How much worse a place is as far away as it gets, because what is heard has to stay with the pictures.
const DISTANCE: f32 = 0.1;

/// What nobody needs any more goes as soon as it is that much. All the rest has to move for that.
const PILE: usize = 1 << 15;

#[derive(Debug)]
pub struct Stretch {
    speed: f64,
    /// The part of the sound that is still needed, and the number of its first moment.
    input: Vec<Moment>,
    start: usize,
    /// How many moments there were so far.
    heard: usize,
    /// How many halves of a piece were handed on.
    count: usize,
    /// Where the last piece begins.
    piece: usize,
    /// How loud each moment is of a piece that fades in.
    fade: Vec<f32>,
    is_over: bool,
}

impl Stretch {
    /// 2 makes it half as long.
    pub fn new(speed: f64) -> Self {
        let fade = |index: usize| ((1.0 - (PI * (index as f64 + 0.5) / HALF as f64).cos()) / 2.0) as f32;
        Self {
            speed,
            input: Vec::new(),
            start: 0,
            heard: 0,
            count: 0,
            piece: 0,
            fade: (0..HALF).map(fade).collect(),
            is_over: false,
        }
    }

    /// Takes more of the sound, and hands on whatever is ready.
    pub fn add(&mut self, sound: &[Moment], ready: &mut Vec<Moment>) {
        self.input.extend_from_slice(sound);
        self.heard += sound.len();
        while self.needed() <= self.heard {
            self.step(ready);
        }
    }

    /// Hands on the rest. Nothing may come afterwards.
    pub fn finish(&mut self, ready: &mut Vec<Moment>) {
        if mem::replace(&mut self.is_over, true) {
            return;
        }
        let total = (self.heard as f64 / self.speed).round() as usize;
        while self.count * HALF < total {
            // It is silent after the end.
            let needed = self.needed() - self.start;
            self.input.resize(needed.max(self.input.len()), [0.0; 2]);
            self.step(ready);
        }
        let excess = (self.count * HALF).saturating_sub(total);
        ready.truncate(ready.len().saturating_sub(excess));
    }

    /// Where the next piece would begin if only the time counted: what is in its middle is heard when it should be.
    fn ideal(&self) -> usize {
        let middle = ((self.count + 1) * HALF) as f64 * self.speed;
        (middle.round() as usize).saturating_sub(HALF)
    }

    /// So many moments have to be known for the next step.
    fn needed(&self) -> usize {
        self.ideal() + REACH + 2 * HALF
    }

    fn step(&mut self, ready: &mut Vec<Moment>) {
        if self.count == 0 {
            ready.extend_from_slice(&self.input[..HALF]);
        } else {
            let place = self.best();
            let (old, new) = (self.half(self.piece + HALF), self.half(place));
            ready.extend(old.iter().zip(new).zip(&self.fade).map(|((old, new), share)| {
                let between = |old: f32, new: f32| old + (new - old) * share;
                [between(old[0], new[0]), between(old[1], new[1])]
            }));
            self.piece = place;
        }
        self.count += 1;
        let rest = (self.piece + HALF).min(self.ideal().saturating_sub(REACH)).saturating_sub(self.start);
        if rest >= PILE {
            self.input.drain(..rest);
            self.start += rest;
        }
    }

    fn half(&self, place: usize) -> &[Moment] {
        &self.input[place - self.start..][..HALF]
    }

    /// Where the next piece continues the last one best.
    fn best(&self) -> usize {
        let ideal = self.ideal();
        let first = ideal.saturating_sub(REACH);
        let after = together(self.half(self.piece + HALF));
        let room = together(&self.input[first - self.start..ideal + REACH + HALF - self.start]);
        let favour = |place: usize| {
            let distance = (first + place).abs_diff(ideal) as f32 / REACH as f32;
            1.0 - DISTANCE * distance * distance
        };
        let (thin, thin_room) = (thinned(&after), thinned(&room));
        let places = 0..=thin_room.len() - thin.len();
        let Some(found) = most_alike(&thin, &thin_room, places, |place| favour(place * COARSE)) else { return ideal };
        let (near, last) = (found * COARSE, room.len() - HALF);
        let places = near.saturating_sub(COARSE - 1)..=(near + COARSE - 1).min(last);
        most_alike(&after, &room, places, favour).map_or(ideal, |place| first + place)
    }
}

/// Both sides as one. Not with the same strength, because sides that are each other's opposite would leave nothing.
fn together(sound: &[Moment]) -> Vec<f32> {
    sound.iter().map(|[left, right]| left + right / 2.0).collect()
}

fn thinned(sound: &[f32]) -> Vec<f32> {
    sound.as_chunks::<COARSE>().0.iter().map(|part| part.iter().sum::<f32>()).collect()
}

/// Which of the places in `room` is most like `after`. Nothing where it is silent.
fn most_alike(
    after: &[f32],
    room: &[f32],
    places: impl Iterator<Item = usize>,
    favour: impl Fn(usize) -> f32,
) -> Option<usize> {
    let scored = places.filter_map(|place| {
        let (product, loudness) = compared(after, &room[place..][..after.len()]);
        (loudness > 1e-9 && product > 0.0).then(|| (place, product / loudness.sqrt() * favour(place)))
    });
    scored.max_by(|one, other| one.1.total_cmp(&other.1)).map(|(place, _)| place)
}

/// The product of both, and the second one's with itself.
fn compared(one: &[f32], other: &[f32]) -> (f32, f32) {
    let (mut product, mut loudness) = ([0.0_f32; LANES], [0.0_f32; LANES]);
    for (one, other) in one.as_chunks::<LANES>().0.iter().zip(other.as_chunks::<LANES>().0) {
        for (lane, (one, other)) in one.iter().zip(other).enumerate() {
            product[lane] += one * other;
            loudness[lane] += other * other;
        }
    }
    (product.iter().sum(), loudness.iter().sum())
}

#[cfg(test)]
mod tests {
    use super::*;

    const RATE: usize = 48_000;

    fn tone(pitch: f64, count: usize) -> Vec<Moment> {
        let level = |index: usize| ((2.0 * PI * pitch * index as f64 / RATE as f64).sin() / 2.0) as f32;
        (0..count).map(|index| [level(index), level(index)]).collect()
    }

    fn stretched(sound: &[Moment], speed: f64, piece: usize) -> Vec<Moment> {
        let (mut stretch, mut ready) = (Stretch::new(speed), Vec::new());
        sound.chunks(piece).for_each(|piece| stretch.add(piece, &mut ready));
        stretch.finish(&mut ready);
        ready
    }

    #[test]
    fn has_the_length_that_was_asked_for() {
        for speed in [0.25, 0.5, 0.9, 1.1, 1.5, 2.0, 4.0] {
            for count in [0, 1, 100, 5_000, 50_000] {
                let found = stretched(&tone(300.0, count), speed, 4_800);
                assert_eq!(found.len(), (count as f64 / speed).round() as usize, "{count} at {speed}");
            }
        }
    }

    #[test]
    fn a_tone_keeps_its_pitch_and_its_loudness() {
        for pitch in [110.0, 440.0, 1_234.5] {
            for speed in [0.25, 0.5, 0.8, 1.25, 2.0, 4.0] {
                let found = stretched(&tone(pitch, 2 * RATE), speed, 4_800);
                let middle = &found[found.len() / 4..found.len() / 4 * 3];
                let waves = middle.windows(2).filter(|pair| pair[0][0] < 0.0 && pair[1][0] >= 0.0).count();
                let found = waves as f64 * RATE as f64 / middle.len() as f64;
                // Somewhere in the first and the last wave it begins and ends.
                let off = 0.005 * pitch + RATE as f64 / middle.len() as f64;
                assert!((found - pitch).abs() <= off, "{pitch} at {speed} became {found}");
                let power = middle.iter().map(|moment| f64::from(moment[0]).powi(2)).sum::<f64>() / middle.len() as f64;
                assert!((power.sqrt() - 0.353_6).abs() < 0.012, "{pitch} at {speed} is {} loud", power.sqrt());
            }
        }
    }

    /// Short sounds in silence, such as those of keys.
    #[test]
    fn clicks_keep_their_distance() {
        const CLICK: usize = RATE / 50;
        let (distance, count) = (RATE / 2, 6);
        let mut sound = vec![[0.0; 2]; distance * count];
        for index in 0..count {
            sound[distance * index + distance / 2..][..CLICK].copy_from_slice(&tone(1_000.0, CLICK));
        }
        for speed in [0.5, 1.5, 2.0] {
            let found = stretched(&sound, speed, 4_800);
            let slowness = 1.0 / f64::min(speed, 1.0);
            for index in 0..count {
                let expected = (distance * index + distance / 2 + CLICK / 2) as f64 / speed;
                let reach = 0.1 * slowness * RATE as f64;
                let (from, to) = ((expected - reach) as usize, ((expected + reach) as usize).min(found.len()));
                let power = |at: usize| f64::from(found[at][0]).powi(2);
                let whole: f64 = (from..to).map(power).sum();
                let middle = (from..to).map(|at| at as f64 * power(at)).sum::<f64>() / whole;
                // An eighth is the mean power of the tone.
                assert!(whole > CLICK as f64 / 8.0 / 100.0, "the click {index} is gone at {speed}");
                let off = (middle - expected).abs() / RATE as f64;
                assert!(off < 0.03 * slowness, "the click {index} is off by {off} s at {speed}");
            }
        }
    }

    #[test]
    fn it_does_not_matter_how_the_sound_comes_in() {
        let (left, right) = (tone(220.0, 30_000), tone(331.0, 30_000));
        let sound: Vec<Moment> = left.iter().zip(&right).map(|(left, right)| [left[0], right[0]]).collect();
        for speed in [0.5, 1.7, 4.0] {
            let whole = stretched(&sound, speed, sound.len());
            for piece in [1, 777, 4_096] {
                assert!(stretched(&sound, speed, piece) == whole, "pieces of {piece} at {speed}");
            }
        }
    }

    #[test]
    fn silence_stays_silent() {
        let found = stretched(&vec![[0.0; 2]; 20_000], 1.3, 4_800);
        assert!(found.iter().all(|moment| *moment == [0.0; 2]));
    }
}
