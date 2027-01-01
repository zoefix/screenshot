//! What there is to know of a movie before anything is done with it.

use screenshot_recording::{Codec, MovieAbout, Sound};

use crate::container::{Content, Track};
use crate::span::seconds;

/// As many pictures in a second as a movie has of which nobody knows that.
const USUAL_RATE: f64 = 60.0;

#[derive(Debug, Clone, PartialEq)]
pub struct Footage {
    pub length: i64,
    /// Of the pictures, in pixels.
    pub size: (u32, u32),
    /// Pictures in each second, on average.
    pub rate: f64,
    /// The same while something happens on the screen. Otherwise it has hardly any.
    pub peak: f64,
    /// Of the pictures alone, in each second.
    pub bit_rate: f64,
    /// Nothing for one that this app does not write.
    pub codec: Option<Codec>,
    /// How many tracks there are to be heard.
    pub sounds: usize,
    /// Of the whole file.
    pub bytes: u64,
}

impl Footage {
    /// Nothing when there are no pictures.
    pub fn of(tracks: &[Track], bytes: u64) -> Option<Self> {
        let pictures = tracks.iter().find(|track| track.content == Content::Pictures)?;
        let length = tracks.iter().map(Track::length).max()?;
        let size = pictures.picture_size().filter(|(width, height)| *width > 0 && *height > 0)?;
        let time = seconds(pictures.length());
        if time <= 0.0 || pictures.samples.is_empty() {
            return None;
        }
        let bits = pictures.samples.iter().map(|sample| f64::from(sample.size) * 8.0).sum::<f64>();
        let rate = pictures.samples.len() as f64 / time;
        Some(Self {
            length,
            size,
            rate,
            peak: peak(pictures).unwrap_or(USUAL_RATE).max(rate),
            bit_rate: bits / time,
            codec: match &pictures.kind() {
                b"avc1" | b"avc3" => Some(Codec::H264),
                b"hvc1" | b"hev1" => Some(Codec::Hevc),
                _ => None,
            },
            sounds: tracks.iter().filter(|track| track.content == Content::Sound).count(),
            bytes,
        })
    }

    /// For one whose file only the system understands.
    pub fn guessed(length: i64, size: (u32, u32), rate: Option<f64>, sounds: usize, bytes: u64) -> Self {
        let rate = rate.filter(|rate| (1.0..=240.0).contains(rate)).unwrap_or(USUAL_RATE);
        let bit_rate = bytes as f64 * 8.0 / seconds(length).max(0.1);
        Self { length, size, rate, peak: rate.max(USUAL_RATE), bit_rate, codec: None, sounds, bytes }
    }

    pub fn about(&self) -> MovieAbout {
        // The recorder writes what the computer plays first, and the microphone after that.
        let sounds = match self.sounds {
            2 => vec![Sound::System, Sound::Microphone],
            count => vec![Sound::System; count],
        };
        MovieAbout {
            seconds: seconds(self.length),
            width: self.size.0,
            height: self.size.1,
            rate: self.rate,
            bytes: self.bytes,
            sounds,
            // The movie does not know. Whoever opens it on a computer without one says so.
            has_card: true,
        }
    }
}

/// How fast pictures follow each other when they come one right after the other. Most of them do, because nothing comes
/// at all while nothing happens.
fn peak(pictures: &Track) -> Option<f64> {
    let mut durations: Vec<u32> = pictures.samples.iter().map(|sample| sample.duration).collect();
    durations.sort_unstable();
    // A few may be shorter by accident.
    let usual = durations.get(durations.len() / 10).filter(|duration| **duration > 0)?;
    Some((f64::from(pictures.scale) / f64::from(*usual)).round().clamp(1.0, 240.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::container::testing::{movie, sound};

    #[test]
    fn a_movie_says_what_it_is() {
        // Two seconds full of movement, and then a picture that stays for eight.
        let mut durations = [1500; 120];
        durations[119] += 8 * 90_000;
        let tracks = [movie(b"avc1", (1280, 720), &durations), sound(469)];
        let footage = Footage::of(&tracks, 5000).unwrap();
        assert_eq!((footage.size, footage.codec, footage.sounds), ((1280, 720), Some(Codec::H264), 1));
        assert!((footage.rate - 12.0).abs() < 1e-6 && footage.peak == 60.0, "{footage:?}");
        // The test movies have 100 bytes in each picture.
        assert!((footage.bit_rate - 9600.0).abs() < 1e-6, "{footage:?}");
        let about = footage.about();
        assert!((about.seconds - 10.0).abs() < 0.01 && about.sounds == [Sound::System]);
        assert_eq!((about.width, about.height, about.bytes), (1280, 720, 5000));
    }

    #[test]
    fn the_second_sound_is_the_microphone() {
        let tracks = [movie(b"hvc1", (64, 64), &[3000; 30]), sound(10), sound(10)];
        let footage = Footage::of(&tracks, 1).unwrap();
        assert_eq!(footage.about().sounds, [Sound::System, Sound::Microphone]);
        assert_eq!((footage.codec, footage.peak), (Some(Codec::Hevc), 30.0));
    }

    #[test]
    fn without_pictures_it_is_no_movie() {
        assert_eq!(Footage::of(&[sound(10)], 1), None);
        assert_eq!(Footage::of(&[movie(b"avc1", (64, 64), &[])], 1), None);
        assert_eq!(Footage::of(&[], 1), None);
    }

    #[test]
    fn guesses_what_nobody_knows() {
        let footage = Footage::guessed(8 * crate::span::SECOND, (640, 480), Some(f64::NAN), 0, 1_000_000);
        assert_eq!((footage.rate, footage.peak, footage.bit_rate), (60.0, 60.0, 1e6));
        assert!(footage.about().sounds.is_empty());
    }
}
