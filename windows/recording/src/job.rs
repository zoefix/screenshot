//! What is to be recorded, and how large the movie becomes.

use std::path::PathBuf;

use screenshot_settings::RecordFormat;
use serde::{Deserialize, Serialize};

/// Smaller areas are not worth a movie, in pixels.
pub const LEAST_SIDE: u32 = 32;

/// What every player can do with H.264: no side longer than this, and no more pixels in a second than those of a 4K movie
/// with 64 pictures.
const LONGEST_H264: (f64, f64) = (4096.0, 2304.0);
const FASTEST_H264: f64 = 3840.0 * 2160.0 * 64.0;
/// What becomes of anything beyond that.
const USUAL_H264: (f64, f64) = (3840.0, 2160.0);
const LONGEST_HEVC: (f64, f64) = (8192.0, 4320.0);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Codec {
    H264,
    Hevc,
}

impl Codec {
    /// Animations are made from a movie afterwards.
    pub fn of(format: RecordFormat) -> Self {
        if format == RecordFormat::Hevc { Self::Hevc } else { Self::H264 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Sound {
    /// What the computer plays.
    System,
    Microphone,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum Source {
    /// `name` is that of the system, such as `\\.\DISPLAY1`. `area` is left, top, width and height in pixels from the top
    /// left corner of the display, or nothing for all of it.
    Display { name: String, area: Option<[u32; 4]> },
    /// The window alone, wherever it moves.
    Window { handle: u64 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecordJob {
    pub source: Source,
    /// Of the movie, in pixels. Even numbers.
    pub width: u32,
    pub height: u32,
    /// Pictures in each second, at most.
    pub rate: u32,
    pub codec: Codec,
    pub records_system_sound: bool,
    /// The identifier of the microphone, an empty text for the one that the system uses, or nothing for none.
    pub microphone: Option<String>,
    pub shows_pointer: bool,
    /// The process whose sounds are left out, together with all that it has started.
    pub silent_process: u32,
    /// Where the movie is made, as `UNFINISHED`. It exists, and nothing else is in it.
    pub folder: PathBuf,
}

impl RecordJob {
    /// In the order of their tracks.
    pub fn sounds(&self) -> Vec<Sound> {
        let microphone = self.microphone.as_ref().map(|_| Sound::Microphone);
        self.records_system_sound.then_some(Sound::System).into_iter().chain(microphone).collect()
    }
}

/// A movie that is finished.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Recorded {
    /// The name of the file in the folder of the job.
    pub file: String,
    /// Without pauses.
    pub seconds: f64,
    pub bytes: u64,
    pub width: u32,
    pub height: u32,
    /// The tracks with sounds, in their order.
    pub sounds: Vec<Sound>,
    /// Pictures that should be in it and are not, because something was too slow.
    pub lost: u64,
}

/// How large a movie of an area becomes: even numbers of pixels that the encoder and the players can deal with. With
/// `is_reduced` there is one pixel for each point.
pub fn movie_size((width, height): (u32, u32), scale: f64, rate: u32, codec: Codec, is_reduced: bool) -> (u32, u32) {
    let factor = if is_reduced { 1.0 / scale.max(1.0) } else { 1.0 };
    let (width, height) = (f64::from(width) * factor, f64::from(height) * factor);
    let (long, short) = (width.max(height), width.min(height));
    let fits = |(longest, widest): (f64, f64)| (longest / long).min(widest / short).min(1.0);
    let factor = match codec {
        Codec::Hevc => fits(LONGEST_HEVC),
        Codec::H264 if fits(LONGEST_H264) == 1.0 && width * height * f64::from(rate) <= FASTEST_H264 => 1.0,
        Codec::H264 => fits(USUAL_H264),
    };
    let even = |length: f64| ((length * factor / 2.0 + 1e-6).floor() as u32 * 2).max(2);
    (even(width), even(height))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn movies_have_the_size_of_what_they_show() {
        let size = |area, scale, is_reduced| movie_size(area, scale, 60, Codec::H264, is_reduced);
        assert_eq!(size((1920, 1080), 1.0, false), (1920, 1080));
        assert_eq!(size((1921, 1081), 1.5, false), (1920, 1080));
        assert_eq!(size((3840, 2160), 2.0, false), (3840, 2160));
        assert_eq!(size((3840, 2160), 2.0, true), (1920, 1080));
        assert_eq!(size((1, 1), 1.0, false), (2, 2));
    }

    #[test]
    fn what_players_cannot_do_gets_smaller() {
        assert_eq!(movie_size((5120, 2880), 2.0, 60, Codec::H264, false), (3840, 2160));
        assert_eq!(movie_size((3440, 1440), 1.0, 60, Codec::H264, false), (3440, 1440));
        assert_eq!(movie_size((3840, 2160), 1.0, 120, Codec::H264, false), (3840, 2160));
        assert_eq!(movie_size((2880, 5120), 2.0, 60, Codec::H264, false), (2160, 3840));
        assert_eq!(movie_size((5120, 2880), 2.0, 60, Codec::Hevc, false), (5120, 2880));
        let (width, height) = movie_size((15360, 8640), 3.0, 60, Codec::Hevc, false);
        assert!(width <= 8192 && height <= 4320 && width % 2 == 0 && height % 2 == 0);
    }

    #[test]
    fn sounds_keep_their_order() {
        let source = Source::Display { name: r"\\.\DISPLAY1".to_owned(), area: None };
        let mut job = RecordJob {
            source,
            width: 64,
            height: 64,
            rate: 60,
            codec: Codec::of(RecordFormat::Gif),
            records_system_sound: true,
            microphone: Some(String::new()),
            shows_pointer: true,
            silent_process: 1,
            folder: PathBuf::from("somewhere"),
        };
        assert_eq!(job.sounds(), [Sound::System, Sound::Microphone]);
        job.records_system_sound = false;
        assert_eq!((job.sounds(), job.codec), (vec![Sound::Microphone], Codec::H264));
    }
}
