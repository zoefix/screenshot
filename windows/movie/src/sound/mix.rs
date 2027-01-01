//! Makes a single sound of all that are to be heard.

use super::stretch::Stretch;
use super::{Moment, moments, time};
use crate::span::Span;
use crate::trouble::Trouble;

/// Moments that are read at a time: a tenth of a second.
const PIECE: usize = 4_800;

/// Nothing gets louder than this many times.
const LOUDEST: f64 = 2.0;

/// From here on loud moments get softer, when several sounds together may be too loud.
const KNEE: f32 = 0.9;

/// Something that can be heard from the beginning of a span until its end, and is silent after that.
pub trait Track {
    fn read(&mut self, sound: &mut [Moment]) -> Result<(), Trouble>;
}

/// The sounds that are left with their volumes. What nobody is to hear must not be in the file either. Sounds beyond
/// the end of the list keep their volume.
pub fn audible(count: usize, volumes: &[f64]) -> Vec<(usize, f32)> {
    let volume = |index: usize| volumes.get(index).copied().filter(|volume| volume.is_finite()).unwrap_or(1.0);
    (0..count)
        .map(|index| (index, volume(index).clamp(0.0, LOUDEST) as f32))
        .filter(|(_, volume)| *volume > 0.0)
        .collect()
}

#[derive(Debug)]
pub struct Mix<T> {
    tracks: Vec<(T, f32)>,
    /// Moments of the movie that nobody has read yet.
    left: usize,
    /// Only when the movie gets faster or slower.
    stretch: Option<Stretch>,
    is_loud: bool,
    /// Moments that were handed on.
    given: i64,
    one: Vec<Moment>,
}

impl<T: Track> Mix<T> {
    pub fn new(tracks: Vec<(T, f32)>, span: &Span) -> Self {
        Self {
            is_loud: tracks.iter().map(|(_, volume)| volume).sum::<f32>() > 1.0,
            tracks,
            left: usize::try_from(moments(span.end - span.start)).unwrap_or(0),
            stretch: (span.speed != 1.0).then(|| Stretch::new(span.speed)),
            given: 0,
            one: Vec::new(),
        }
    }

    /// The next piece with its time in the result. Nothing at the end.
    pub fn next(&mut self) -> Result<Option<(i64, Vec<Moment>)>, Trouble> {
        loop {
            let count = self.left.min(PIECE);
            let mut sound = self.read(count)?;
            self.left -= count;
            let is_over = self.left == 0;
            if let Some(stretch) = &mut self.stretch {
                let mut stretched = Vec::new();
                stretch.add(&sound, &mut stretched);
                if is_over {
                    stretch.finish(&mut stretched);
                }
                sound = stretched;
            }
            if !sound.is_empty() {
                let start = time(self.given);
                self.given += sound.len() as i64;
                return Ok(Some((start, sound)));
            }
            if is_over {
                return Ok(None);
            }
        }
    }

    fn read(&mut self, count: usize) -> Result<Vec<Moment>, Trouble> {
        let mut sound = vec![[0.0; 2]; count];
        if count == 0 {
            return Ok(sound);
        }
        self.one.resize(count, [0.0; 2]);
        for (track, volume) in &mut self.tracks {
            track.read(&mut self.one)?;
            for (sum, moment) in sound.iter_mut().zip(&self.one) {
                sum[0] += moment[0] * *volume;
                sum[1] += moment[1] * *volume;
            }
        }
        if self.is_loud {
            sound.iter_mut().for_each(|moment| *moment = moment.map(soft));
        }
        Ok(sound)
    }
}

/// Brings everything between -1 and 1, without the crackling that cutting it off would make.
fn soft(level: f32) -> f32 {
    let over = level.abs() - KNEE;
    if over <= 0.0 { level } else { (KNEE + (1.0 - KNEE) * (over / (1.0 - KNEE)).tanh()).copysign(level) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::span::SECOND;

    /// Always as loud, until it is over.
    struct Hum {
        level: f32,
        left: usize,
    }

    impl Track for Hum {
        fn read(&mut self, sound: &mut [Moment]) -> Result<(), Trouble> {
            let count = sound.len().min(self.left);
            sound.fill([0.0; 2]);
            sound[..count].fill([self.level, -self.level]);
            self.left -= count;
            Ok(())
        }
    }

    fn mixed(tracks: Vec<(Hum, f32)>, span: &Span) -> Vec<Moment> {
        let mut mix = Mix::new(tracks, span);
        let mut all = Vec::new();
        while let Some((start, sound)) = mix.next().unwrap() {
            assert_eq!(moments(start), all.len() as i64, "nothing is left out");
            all.extend(sound);
        }
        assert_eq!(mix.next(), Ok(None));
        all
    }

    fn span(seconds: f64, speed: f64) -> Span {
        Span::new(None, Some(seconds), speed, 100 * SECOND).unwrap()
    }

    #[test]
    fn everybody_is_heard_as_loud_as_wanted() {
        let tracks = vec![(Hum { level: 0.5, left: 48_000 }, 0.5), (Hum { level: 0.25, left: 24_000 }, 0.5)];
        let sound = mixed(tracks, &span(1.5, 1.0));
        assert_eq!(sound.len(), 72_000);
        assert!(sound[..24_000].iter().all(|moment| *moment == [0.375, -0.375]));
        assert!(sound[24_000..48_000].iter().all(|moment| *moment == [0.25, -0.25]));
        assert!(sound[48_000..].iter().all(|moment| *moment == [0.0; 2]));
    }

    #[test]
    fn together_they_are_never_too_loud() {
        let loud = || Hum { level: 0.9, left: usize::MAX };
        let sound = mixed(vec![(loud(), 2.0), (loud(), 1.0)], &span(0.5, 1.0));
        assert!(sound.iter().all(|[left, right]| (0.99..=1.0).contains(left) && *right == -*left));
        // A single sound stays what it is.
        let sound = mixed(vec![(Hum { level: 0.99, left: usize::MAX }, 1.0)], &span(0.5, 1.0));
        assert!(sound.iter().all(|moment| moment[0] == 0.99));
        assert_eq!((soft(0.5), soft(-0.9)), (0.5, -0.9));
        assert!(soft(0.95) > 0.9 && soft(0.95) < soft(1.0) && soft(1.0) < 1.0);
    }

    #[test]
    fn a_faster_sound_is_shorter() {
        for speed in [0.25, 0.5, 1.25, 2.0, 4.0] {
            let sound = mixed(vec![(Hum { level: 0.5, left: usize::MAX }, 1.0)], &span(2.0, speed));
            let expected = (96_000.0 / speed).round() as i64;
            assert!((sound.len() as i64 - expected).abs() <= 1, "{speed}: {}", sound.len());
        }
    }

    #[test]
    fn nobody_hears_what_is_off() {
        assert_eq!(audible(3, &[0.0, 0.5]), [(1, 0.5), (2, 1.0)]);
        assert_eq!(audible(2, &[f64::NAN, 9.0]), [(0, 1.0), (1, 2.0)]);
        assert!(audible(1, &[-1.0]).is_empty() && audible(0, &[]).is_empty());
    }

    #[test]
    fn without_tracks_it_is_silent() {
        let sound = mixed(Vec::new(), &span(0.25, 1.0));
        assert!(sound.len() == 12_000 && sound.iter().all(|moment| *moment == [0.0; 2]));
    }
}
