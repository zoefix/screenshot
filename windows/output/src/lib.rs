//! What becomes of the pixels that the user has selected: how the image looks, where it goes and in which format.
//!
//! Most images are finished right here. A format, a picture or a text that needs a library of the system is left to
//! `screenshot-encoder.exe`, because such libraries never give their memory back.

use std::fmt;
use std::path::{Path, PathBuf};

use screenshot_settings::{ImageFormat, OutputStyle, Settings};

/// What was on the screen: BGRA, the first row first, without gaps between the rows.
#[derive(Debug, Clone, PartialEq)]
pub struct Shot {
    pub pixels: Vec<u8>,
    pub width: u32,
    pub height: u32,
    /// Pixels per point.
    pub scale: f64,
    /// The pixels are premultiplied, and the corners of a window are transparent already.
    pub is_shaped: bool,
}

/// How an image is meant to look. Read from the settings once, so that a change halfway through cannot mix two looks.
#[derive(Debug, Clone, PartialEq)]
pub struct Style {
    pub(crate) style: OutputStyle,
}

/// The folders and texts that depend on the user.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Surroundings {
    /// Where images go as long as the user has chosen nothing.
    pub save_folder: PathBuf,
    /// The template for names as long as the user has chosen none.
    pub file_name: String,
    /// The user's own backdrops.
    pub backdrops: PathBuf,
    /// The picture on the desktop.
    pub wallpaper: Option<PathBuf>,
}

/// What a file name can tell.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Source {
    /// The program that the window in the picture belongs to, as its users call it.
    pub app: Option<String>,
    pub window: Option<String>,
}

/// What to make of a shot.
#[derive(Debug, Clone, PartialEq)]
pub struct Order {
    pub style: Style,
    /// A PNG and a bitmap for the clipboard.
    pub for_clipboard: bool,
    pub file: Option<FileOrder>,
    /// A small picture of the result that fits into so many pixels.
    pub thumbnail: Option<(u32, u32)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FileOrder {
    pub path: PathBuf,
    pub format: ImageFormat,
    /// From 0 to 1.
    pub quality: f64,
}

/// BGRA, premultiplied, without gaps.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Thumbnail {
    pub pixels: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Finished {
    /// Of the finished image, in pixels.
    pub size: (u32, u32),
    /// With a transparent background. Empty if nobody has asked for it.
    pub png: Vec<u8>,
    /// A device independent bitmap on white: BITMAPINFOHEADER and the rows, the last one first.
    pub bitmap: Vec<u8>,
    pub thumbnail: Option<Thumbnail>,
    pub file: Option<PathBuf>,
}

/// Why there is no image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    /// The key of the text for the user.
    pub text: &'static str,
    /// For those who look for the reason. Contains no names of files and folders.
    pub detail: String,
}

impl fmt::Display for Failure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}: {}", self.text, self.detail)
    }
}

impl std::error::Error for Failure {}

impl Style {
    /// The style of the settings, or the one that the user has picked for a single image.
    pub fn new(settings: &Settings, surroundings: &Surroundings, picked: Option<OutputStyle>) -> Self {
        let _ = surroundings;
        Self { style: picked.unwrap_or_else(|| settings.get(&screenshot_settings::key::STYLE)) }
    }
}

/// Finishes an image, here or in a process of its own. Takes its time, so nobody should wait for it.
pub fn finish(shot: Shot, order: &Order) -> Result<Finished, Failure> {
    let _ = (shot, order);
    Err(Failure { text: "error.capture.failed", detail: "not written yet".into() })
}

/// Where the next image goes: a name that no other file has, in a folder that is there afterwards.
pub fn destination(
    settings: &Settings,
    surroundings: &Surroundings,
    source: &Source,
    size: (u32, u32),
) -> Result<FileOrder, Failure> {
    let _ = (settings, surroundings, source, size);
    Err(Failure { text: "error.save.failed", detail: "not written yet".into() })
}

/// Makes a file of the user a backdrop. Returns what goes into the setting `style.backdropPicture`.
pub fn add_backdrop(file: &Path, surroundings: &Surroundings) -> Result<String, Failure> {
    let _ = (file, surroundings);
    Err(Failure { text: "backdrop.failed", detail: "not written yet".into() })
}

/// Deletes the backdrops that neither the settings nor a kept look use any more.
pub fn tidy_backdrops(settings: &Settings, surroundings: &Surroundings) {
    let _ = (settings, surroundings);
}
