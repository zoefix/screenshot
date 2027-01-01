//! The conversation about a recording or a replay.

use std::path::PathBuf;

use screenshot_settings::{CameraCorner, CameraShape};
use serde::{Deserialize, Serialize};

use crate::{RecordJob, Recorded, Sound};

/// What the one that records is asked to do.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum ToRecorder {
    /// Gets everything ready: pictures and sounds come in, but nothing is written. Takes the place of a job that has not
    /// begun. The answer is `Ready` or `Failed`.
    Prepare { job: RecordJob },
    /// The movie begins now, with what is on the screen. The answer is `Started` or `Failed`.
    Start,
    /// What happens during a pause is not in the movie.
    Pause { is_paused: bool },
    /// Silence instead of these sounds from now on. An empty list brings all of them back.
    Mute { sounds: Vec<Sound> },
    /// The answer is `Finished` or `Failed`.
    Stop,
    /// Stops and deletes what there is. The answer is `Discarded`.
    Discard,
    /// Shows what a camera sees in a window of its own, which is part of the picture, or changes how. Nothing takes the
    /// window away. The program that records owns that window, so nobody has to pass pictures around.
    Camera { look: Option<CameraLook> },
    /// Only with `--replay`, and instead of `Prepare` and `Start`: keeps the last seconds from now on. The folder of the
    /// job is where they are kept. The answer is `Started` or `Failed`.
    Keep { job: RecordJob, seconds: u32 },
    /// Makes a movie of what has been kept in this folder, as `UNFINISHED`, and goes on meanwhile. The answer is `Finished`
    /// or `Failed`.
    Save { folder: PathBuf },
}

/// What it says, asked or not.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum FromRecorder {
    /// The size may be smaller than the one that was asked for, if no encoder can do more.
    Ready {
        width: u32,
        height: u32,
        /// Without help of a graphics card. Large movies may lose pictures then.
        is_slow: bool,
    },
    Started,
    /// A few times in each second. Before a movie begins only the loudness counts.
    Progress {
        /// Of the movie, without pauses.
        seconds: f64,
        bytes: u64,
        /// The loudest moment since the last time, from 0 to 1. Nothing for a sound that is not recorded.
        system: Option<f32>,
        microphone: Option<f32>,
    },
    /// Behind it come the pixels of the first picture, of the last one for a replay, in small: BGRA without gaps.
    Finished {
        movie: Recorded,
        ending: Ending,
        poster: (u32, u32),
    },
    Discarded,
    /// There is no movie, or there cannot be one.
    Failed {
        problem: Problem,
    },
    /// The user does not let programs use this one, or it does not work. Everything else goes on without it.
    Denied {
        device: Device,
        is_forbidden: bool,
    },
    /// The user has moved the window of the camera, or has changed it with the mouse or its menu. Nothing if it was closed.
    CameraChanged {
        look: Option<CameraLook>,
    },
}

/// Why a movie is finished.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Ending {
    /// Somebody has asked for it.
    Asked,
    /// The window was closed, or the display is gone.
    SourceGone,
    DiskFull,
    /// Something went wrong, but what was recorded before that is there.
    Broken,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum Problem {
    /// This edition of Windows comes without Media Foundation.
    NoMedia,
    /// The system does not let programs look at the screen.
    NoCapture,
    /// Nothing here can write such a movie.
    NoEncoder,
    /// The window or the display is not there any more.
    SourceGone,
    DiskFull,
    /// Nothing has been kept or recorded yet.
    Nothing,
    /// For reports, and not for people. Names no file and nothing that is on the screen.
    Other {
        detail: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Device {
    Microphone,
    Camera,
}

/// How the window of the camera looks, and where it is.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CameraLook {
    /// The identifier of the camera, or an empty text for the one that the system prefers.
    pub camera: String,
    pub shape: CameraShape,
    /// The diameter in points.
    pub size: f64,
    /// As in a mirror, which is how people know themselves.
    pub is_mirrored: bool,
    pub corner: CameraCorner,
    /// The recorded area on the desktop in pixels: left, top, width and height. The window rests in one of its corners.
    pub area: [i32; 4],
    /// Pixels for each point there.
    pub scale: f64,
}

/// Something that can be chosen.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NamedDevice {
    pub id: String,
    pub name: String,
}

/// What `--devices` prints, as one line of JSON.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Devices {
    pub microphones: Vec<NamedDevice>,
    pub cameras: Vec<NamedDevice>,
}

#[cfg(test)]
mod tests {
    use serde_json::{from_str, json, to_value};

    use super::*;

    #[test]
    fn messages_are_written_as_others_expect_them() {
        let look = CameraLook {
            camera: String::new(),
            shape: CameraShape::Circle,
            size: 144.0,
            is_mirrored: true,
            corner: CameraCorner::BottomRight,
            area: [-10, 20, 300, 200],
            scale: 1.5,
        };
        let expected = json!({"type": "camera", "look": {
            "camera": "", "shape": "circle", "size": 144.0, "isMirrored": true, "corner": "bottomRight",
            "area": [-10, 20, 300, 200], "scale": 1.5,
        }});
        assert_eq!(to_value(ToRecorder::Camera { look: Some(look) }).unwrap(), expected);
        let pause: ToRecorder = from_str(r#"{"type": "pause", "isPaused": true}"#).unwrap();
        assert_eq!(pause, ToRecorder::Pause { is_paused: true });
        let problem = FromRecorder::Failed { problem: Problem::NoMedia };
        assert_eq!(to_value(problem).unwrap(), json!({"type": "failed", "problem": {"kind": "no-media"}}));
    }
}
