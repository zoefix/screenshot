//! What the program that stays open and the one with the windows tell each other. One line of JSON each, over the standard
//! input and output of the second one. Nobody else can listen or join in, because the pipes have no names.

use std::io::{self, BufRead, Read, Write};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{ImageFormat, wipe_bytes};

/// No message is longer. What is comes from somewhere else.
const LONGEST: u64 = 8 << 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StudioWindow {
    Settings,
    /// The steps after the first start.
    Guide,
    Update,
    History,
    /// There can be one for each capture.
    Editor,
    /// Cuts a movie and makes other files of it. There can be one for each movie.
    Movie,
}

/// What can be done with captures of the history.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CaptureAction {
    /// The finished image goes to the clipboard.
    Copy,
    /// It goes to the folder for screenshots.
    Save,
    /// It goes in front of everything.
    Pin,
    /// What is written in them goes to the clipboard.
    Text,
    /// Opens with its texts in another language. Only for a single one.
    Translate,
    /// Files for dragging, which `Used` names.
    Export,
    /// A new capture with all of them next to each other.
    CombineAcross,
    /// The same, one below the other.
    CombineDown,
}

/// The pages of the settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Pane {
    General,
    Shortcuts,
    Capture,
    Style,
    Recording,
    Translation,
    Privacy,
    About,
}

/// A version that can be installed.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct News {
    pub version: String,
    pub title: String,
    /// Markdown.
    pub notes: String,
    pub page: String,
    /// ISO 8601.
    pub published_at: Option<String>,
    /// In bytes.
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "kebab-case")]
pub enum UpdateState {
    /// Nobody has asked yet.
    Unknown,
    Checking,
    /// This is the newest version.
    Current,
    Available {
        news: News,
    },
    /// The share goes from 0 to 1.
    Loading {
        news: News,
        share: f64,
    },
    /// The app ends any moment and comes back as the new version.
    Installing {
        news: News,
    },
    /// `problem` is the key of a text.
    Failed {
        news: Option<News>,
        problem: String,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum ToStudio {
    /// Comes first, and never changes.
    About {
        version: String,
        /// Where images go as long as the user has chosen nothing.
        save_folder: String,
        /// The folder with the user's own backdrops.
        backdrops: String,
        /// The picture on the desktop, if there is one.
        wallpaper: Option<String>,
        /// The folder with the captures that are kept.
        history: String,
    },
    /// Every setting with its value: at the start, and whenever something has changed, whoever did it.
    Settings {
        values: Map<String, Value>,
    },
    /// Shows a window, or brings it to the front.
    Show {
        window: StudioWindow,
        pane: Option<Pane>,
        /// The one that the editor opens.
        capture: Option<String>,
        /// The path of the one to cut.
        movie: Option<String>,
    },
    /// The names of the settings with hot keys that another program has already.
    TakenKeys {
        names: Vec<String>,
    },
    Update(UpdateState),
    /// The formats that this computer can write. Comes a moment after the start, and until then all of them count.
    Formats {
        names: Vec<ImageFormat>,
    },
    /// Something that the user has asked for did not work. `problem` is the key of a text.
    Problem {
        problem: String,
    },
    /// The user has captured something in the guide.
    Tried,
    /// What `Use` has asked for is done. The files are those of `Save` and `Export`, in the order of the captures.
    Used {
        captures: Vec<String>,
        action: CaptureAction,
        files: Vec<String>,
    },
    /// The answer to `ModelKey`, with the same number. A key that is kept never comes along.
    ModelKey {
        id: u32,
        /// There is a key for the address now. After `keep`, whether it is the one that came along.
        is_kept: bool,
        /// A `ModelCheck` of `screenshot-translation`, only after `check`.
        check: Option<Value>,
    },
    /// The answer to `LookAtAssistants`: an `AssistantReport` of `screenshot-translation` for each of them.
    Assistants {
        reports: Vec<Value>,
    },
    /// Ends the program.
    Close,
}

/// What is to happen with the key of a service. Only the program that stays open gets to the keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum KeyAction {
    /// Only says whether there is a key for the address.
    Look,
    /// Tries to reach the service, with the key that comes along or, when that is empty, with the one that is kept for this very
    /// address.
    Check,
    /// Keeps the key that comes along for the address, in place of the one before.
    Keep,
    Forget,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum FromStudio {
    /// Nothing for what the app came with. The answer is `Settings`.
    Change {
        name: String,
        value: Option<Value>,
    },
    /// While the user presses a new hot key, the old ones must not do anything.
    PauseKeys {
        is_paused: bool,
    },
    /// A picture from a file becomes the backdrop.
    AddBackdrop {
        path: String,
    },
    /// Starts a capture. In the guide `Tried` is the answer.
    Capture,
    GuideDone,
    CheckForUpdates,
    InstallUpdate,
    SkipVersion {
        version: String,
    },
    /// The answer is `Used` or `Problem`.
    Use {
        captures: Vec<String>,
        action: CaptureAction,
        /// How many times as many pixels the images get in both directions, if somebody wants them smaller.
        #[serde(default = "as_it_is", skip_serializing_if = "is_as_it_is")]
        scale: f64,
    },
    /// A movie was made in this file. It goes to the clipboard if the user wants that for recordings.
    Made {
        path: String,
    },
    /// Files with pictures from elsewhere. Each becomes a capture and opens in the editor.
    Import {
        paths: Vec<String>,
    },
    /// The answer is `ModelKey` with the same number. A new `check` takes the place of the one before.
    ModelKey {
        id: u32,
        action: KeyAction,
        /// A `ModelAccess` of `screenshot-translation`.
        access: Value,
    },
    /// Which assistants there are on this computer, and what they can think with. The answer is `Assistants`.
    LookAtAssistants,
    /// It ends now and hears nothing any more, which may take a while on a busy computer. `shown` is how often it has heard `Show`.
    Leaving {
        shown: u32,
    },
}

fn as_it_is() -> f64 {
    1.0
}

#[allow(clippy::trivially_copy_pass_by_ref, reason = "the signature is that of serde")]
fn is_as_it_is(scale: &f64) -> bool {
    *scale == 1.0
}

/// The next message, or None when the other side has ended. A line that makes no sense is an error, and the next one may be
/// all right again.
pub fn read_message<T: DeserializeOwned>(from: &mut impl BufRead) -> io::Result<Option<T>> {
    let mut line = Vec::new();
    let length = from.by_ref().take(LONGEST).read_until(b'\n', &mut line)?;
    if length == 0 {
        return Ok(None);
    }
    if length as u64 == LONGEST {
        return Err(io::Error::new(io::ErrorKind::FileTooLarge, "a message that never ends"));
    }
    let message = serde_json::from_slice(&line);
    // There may be a key in it.
    wipe_bytes(&mut line);
    message.map(Some).map_err(io::Error::from)
}

pub fn write_message(to: &mut impl Write, message: &impl Serialize) -> io::Result<()> {
    let mut line = serde_json::to_vec(message)?;
    line.push(b'\n');
    let written = to.write_all(&line);
    wipe_bytes(&mut line);
    written?;
    to.flush()
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use serde_json::json;

    use super::*;

    /// The program with the windows reads the same file in its tests.
    #[test]
    fn both_sides_mean_the_same() {
        let file = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../spec/fixtures/windows/messages.json");
        let all: Map<String, Value> = serde_json::from_str(&fs::read_to_string(file).unwrap()).unwrap();
        for message in all["toStudio"].as_array().unwrap() {
            let read: ToStudio = serde_json::from_value(message.clone()).unwrap();
            assert_eq!(serde_json::to_value(read).unwrap(), *message);
        }
        for message in all["fromStudio"].as_array().unwrap() {
            let read: FromStudio = serde_json::from_value(message.clone()).unwrap();
            assert_eq!(serde_json::to_value(read).unwrap(), *message);
        }
    }

    #[test]
    fn a_line_that_makes_no_sense_does_not_stop_the_next_one() {
        let mut lines: &[u8] = b"{\"type\":\"nonsense\"}\n{\"type\":\"capture\"}\n";
        assert!(read_message::<FromStudio>(&mut lines).is_err());
        assert_eq!(read_message(&mut lines).unwrap(), Some(FromStudio::Capture));
        assert_eq!(read_message::<FromStudio>(&mut lines).unwrap(), None);
    }

    #[test]
    fn is_written_on_one_line() {
        let mut out = Vec::new();
        let message = FromStudio::Change { name: "style.watermark".into(), value: Some(json!("two\nlines")) };
        write_message(&mut out, &message).unwrap();
        assert_eq!(out.iter().filter(|&&byte| byte == b'\n').count(), 1);
        assert_eq!(read_message(&mut out.as_slice()).unwrap(), Some(message));
    }
}
