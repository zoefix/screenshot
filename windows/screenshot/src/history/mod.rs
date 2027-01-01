//! Keeps captures on this computer, so that they can be found, copied and changed later.

#[cfg(windows)]
mod clock;
mod details;
mod excluded;
#[cfg(windows)]
mod file_list;
mod joining;
#[cfg(windows)]
mod keeper;
mod names;
mod placing;
mod sight;
mod turning;
#[cfg(windows)]
mod workshop;

use screenshot_model::MarkDocument;
use screenshot_output::{Shot, Source};
use screenshot_settings::OutputStyle;

pub use self::details::Details;
pub use self::excluded::contains as is_listed;
#[cfg(windows)]
pub use self::file_list::copy_files;
#[cfg(windows)]
pub use self::keeper::Keeper;
pub use self::placing::middle;
pub use self::sight::{Pane, visible};
#[cfg(windows)]
pub use self::workshop::{Made, Workshop};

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

impl Kind {
    const ALL: [Self; 5] = [Self::Selection, Self::Window, Self::Display, Self::Long, Self::Imported];

    pub fn text(self) -> &'static str {
        match self {
            Self::Selection => "selection",
            Self::Window => "window",
            Self::Display => "display",
            Self::Long => "long",
            Self::Imported => "imported",
        }
    }

    /// None for one of a later version.
    fn named(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.text() == text)
    }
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
    /// The identifiers of all programs that can be seen. None when nobody knows.
    pub programs: Option<&'a [String]>,
    /// The finished image in small, as a PNG.
    pub preview: &'a [u8],
}
