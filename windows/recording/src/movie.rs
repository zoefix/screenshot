//! What can be made of a movie: a part of it, faster, smaller, with something around it, or in another format.

use std::path::PathBuf;

use screenshot_output::OutputLook;
use screenshot_settings::RecordFormat;
use serde::{Deserialize, Serialize};

use crate::{Problem, Sound};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum MovieFormat {
    H264,
    Hevc,
    Gif,
    Webp,
    Apng,
    /// Only the sound, compressed or as it is.
    M4a,
    Wav,
}

impl MovieFormat {
    pub const ALL: [Self; 7] = [Self::H264, Self::Hevc, Self::Gif, Self::Webp, Self::Apng, Self::M4a, Self::Wav];

    pub fn extension(self) -> &'static str {
        match self {
            Self::H264 | Self::Hevc => "mp4",
            Self::Gif => "gif",
            Self::Webp => "webp",
            Self::Apng => "png",
            Self::M4a => "m4a",
            Self::Wav => "wav",
        }
    }

    pub fn is_animation(self) -> bool {
        matches!(self, Self::Gif | Self::Webp | Self::Apng)
    }

    pub fn is_sound(self) -> bool {
        matches!(self, Self::M4a | Self::Wav)
    }

    /// Whether what is around the picture may be transparent.
    pub fn has_transparency(self) -> bool {
        matches!(self, Self::Webp | Self::Apng)
    }
}

impl From<RecordFormat> for MovieFormat {
    fn from(format: RecordFormat) -> Self {
        match format {
            RecordFormat::Mp4 => Self::H264,
            RecordFormat::Hevc => Self::Hevc,
            RecordFormat::Gif => Self::Gif,
            RecordFormat::Webp => Self::Webp,
            RecordFormat::Apng => Self::Apng,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MovieJob {
    /// The part to keep, in seconds. Nothing keeps everything from the beginning or until the end.
    pub start: Option<f64>,
    pub end: Option<f64>,
    /// The part of the picture to keep: left, top, width and height in pixels.
    pub crop: Option<[u32; 4]>,
    /// 2 plays twice as fast. The pitch of the sound stays the same.
    pub speed: f64,
    /// For each sound, from 0 to 2. Sounds beyond the end of the list keep their volume.
    pub volumes: Vec<f64>,
    pub format: MovieFormat,
    /// Of the result in pixels, with everything around the picture. The height follows from it. Never larger than it would
    /// be at full size.
    pub width: Option<u32>,
    /// At most so many pictures in a second.
    pub rate: Option<u32>,
    /// 0 to 1, for animations.
    pub quality: f64,
    /// The movie must not get larger than this. Its bit rate, and if need be its size, follow from it.
    pub largest_size: Option<u64>,
    /// Round corners, a shadow, a backdrop and a line of text around the picture. Nothing leaves it as it is.
    pub look: Option<Box<OutputLook>>,
    /// Pixels in each point of the movie, for the lengths of the look.
    pub scale: f64,
}

impl MovieJob {
    /// Changes nothing but the format.
    pub fn new(format: MovieFormat) -> Self {
        Self {
            start: None,
            end: None,
            crop: None,
            speed: 1.0,
            volumes: Vec::new(),
            format,
            width: None,
            rate: None,
            quality: 0.8,
            largest_size: None,
            look: None,
            scale: 1.0,
        }
    }
}

/// What `--export` is asked to do. One at a time, and the next may follow.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum ToExport {
    /// The answer is `About` or `Failed`. `strip` is how many pictures of the movie in small are wanted, evenly spaced, and
    /// how many pixels each of them may have across and down.
    Open { source: PathBuf, strip: (u32, u32, u32) },
    /// The answer is `Progress` again and again, and then `Done` or `Failed`. `target` must not exist, and is deleted again
    /// if something goes wrong. `picture` is the file with the user's own backdrop, if the look has one.
    Export { source: PathBuf, target: PathBuf, job: MovieJob, picture: Option<PathBuf> },
    /// The same for a few pictures from the middle of the part to keep, to find out how large all of it would become. The
    /// answer is `Estimated` or `Failed`.
    Estimate { source: PathBuf, job: MovieJob, picture: Option<PathBuf> },
    /// The one that is being made is not wanted any more. The answer is `Failed` with `Nothing`.
    Cancel,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum FromExport {
    /// Behind it come the pictures of the strip, one after the other, all with this size: BGRA without gaps.
    About {
        movie: MovieAbout,
        strip: (u32, u32, u32),
    },
    /// From 0 to 1.
    Progress {
        share: f64,
    },
    Done {
        bytes: u64,
        width: u32,
        height: u32,
        seconds: f64,
    },
    Estimated {
        bytes: u64,
    },
    /// `smallest` is how small it could get if that was asked for and is not possible.
    Failed {
        problem: Problem,
        smallest: Option<u64>,
    },
}

/// What is known of a movie.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MovieAbout {
    pub seconds: f64,
    pub width: u32,
    pub height: u32,
    /// Pictures in each second, on average.
    pub rate: f64,
    pub bytes: u64,
    /// In the order of the tracks. Movies from elsewhere have only `System`.
    pub sounds: Vec<Sound>,
    /// Whether this computer has a graphics card. Without one, a window that plays the movie stays black.
    pub has_card: bool,
}

#[cfg(test)]
mod tests {
    use serde_json::{from_value, json, to_value};

    use super::*;

    #[test]
    fn a_job_stays_the_same_on_its_way() {
        let job = MovieJob { crop: Some([1, 2, 30, 40]), volumes: vec![0.5], ..MovieJob::new(MovieFormat::Webp) };
        let value = to_value(&job).unwrap();
        assert_eq!((value["format"].clone(), value["speed"].clone()), (json!("webp"), json!(1.0)));
        assert_eq!(from_value::<MovieJob>(value).unwrap(), job);
        assert!(MovieFormat::ALL.iter().all(|format| !(format.is_sound() && format.is_animation())));
    }
}
