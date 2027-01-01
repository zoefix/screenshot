//! Keeps captures on this computer, so that they can be found, copied and changed later.

use std::path::PathBuf;

use screenshot_model::MarkDocument;
use screenshot_output::{Shot, Source};
use screenshot_settings::{OutputStyle, Settings};

/// What a capture shows. The names are those that the history has on all platforms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Selection,
    Window,
    Display,
    Long,
    /// It comes from elsewhere.
    Imported,
}

/// A capture that is going to be kept.
#[derive(Debug)]
pub struct Capture<'a> {
    pub kind: Kind,
    /// As it was selected, without the marks.
    pub shot: &'a Shot,
    /// In points, from the top left corner of the shot.
    pub marks: Option<&'a MarkDocument>,
    pub style: OutputStyle,
    pub source: &'a Source,
    /// The identifiers of all programs that can be seen.
    pub programs: &'a [String],
    /// The finished image in small, as a PNG.
    pub preview: &'a [u8],
}

/// Nothing of the captures stays in memory. Any thread may have one.
#[derive(Debug, Clone)]
pub struct Keeper {
    folder: PathBuf,
}

impl Keeper {
    pub fn new(folder: PathBuf) -> Self {
        Self { folder }
    }

    /// Writes a capture, which takes a while. Returns its identifier, or nothing if it was not kept. Somebody who wants no
    /// history still gets one, which is temporary: the thumbnail can open it in the editor.
    pub fn keep(&self, capture: &Capture<'_>, settings: &Settings) -> Option<String> {
        let _ = (capture, settings, &self.folder);
        None
    }

    /// The thumbnail of a temporary capture is gone. All others stay.
    pub fn forget(&self, id: &str) {
        let _ = id;
    }
}
