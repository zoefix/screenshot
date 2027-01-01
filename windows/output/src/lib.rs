//! What becomes of the pixels that the user has selected: how the image looks, where it goes and in which format.
//!
//! Most images are finished right here. A format, a picture or a text that needs a library of the system is left to
//! `screenshot-encoder.exe`, because such libraries never give their memory back.

mod backdrops;
mod bitmap;
pub mod encoder;
mod files;
mod finishing;
mod limits;
mod look;
mod native;
mod opening;
mod pdf;
mod picture;
mod profile;
mod shrink;
mod style;
#[cfg(test)]
mod testing;
mod watermark;

use std::fmt;
use std::path::{Path, PathBuf};

use screenshot_settings::ImageFormat;

pub use crate::backdrops::{EXTENSION as BACKDROP_EXTENSION, tidy as tidy_backdrops};
pub use crate::encoder::{Frames, Growth, LongFinished, LongImage, Progress};
pub use crate::files::{destination, file_name};
pub use crate::look::{OutputLook, Padding, Shadow};
pub use crate::style::{Edge, Style};

use crate::encoder::Program;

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
    /// Stays the same whatever the program calls itself: the package family of a packaged app, or the file name of the
    /// program in lower case.
    pub program: Option<String>,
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
    /// A device independent bitmap on white: BITMAPINFOHEADER and the rows, the last one first. Very long images have
    /// none.
    pub bitmap: Vec<u8>,
    pub thumbnail: Option<Thumbnail>,
    /// Where the file is. Another one may have taken the name that was ordered, and then this one has a number.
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

/// Finishes an image, here or in a process of its own. Takes its time, so nobody should wait for it.
pub fn finish(shot: Shot, order: &Order) -> Result<Finished, Failure> {
    Program::default().finish(shot, order)
}

/// Makes a file of the user a backdrop. Returns what goes into the setting `style.backdropPicture`.
pub fn add_backdrop(file: &Path, surroundings: &Surroundings) -> Result<String, Failure> {
    Program::default().add_backdrop(file, surroundings)
}

/// The formats that this computer can write. Not every Windows has an encoder for HEIC and AVIF, and the only way to
/// know is to try, which takes a moment.
pub fn available_formats() -> Result<Vec<ImageFormat>, Failure> {
    Program::default().available_formats()
}

/// A picture that does not come from this app.
#[derive(Debug, Clone)]
pub enum Foreign {
    File(PathBuf),
    /// A file that somebody has copied, whatever its format is.
    Bytes(Vec<u8>),
    /// A device independent bitmap, which is a file without its first bytes.
    Bitmap(Vec<u8>),
}

/// Reads a picture in the process of the encoder, because nobody knows what it does to the decoders.
pub fn open_picture(picture: Foreign) -> Result<Shot, Failure> {
    Program::default().open_picture(picture)
}

/// Writes a picture that is in a file already once more, in the format and at the place that somebody wants. Its pixels
/// never come into this process.
pub fn convert(file: &Path, order: &FileOrder) -> Result<PathBuf, Failure> {
    Program::default().convert(file, order)
}

/// Lets a long image begin. `folder` belongs to it alone, and all of its files go there.
pub fn begin_long_image(frames: Frames, folder: &Path) -> Result<LongImage, Failure> {
    Program::default().begin_long_image(frames, folder)
}

/// The same picture with fewer pixels, each of them the average of what it stands for. `row` writes one row of the
/// original. Nothing when it would get larger, or when there is not enough memory.
pub fn shrunk(from: (u32, u32), to: (u32, u32), row: impl Fn(usize, &mut [[u8; 4]]) + Sync) -> Option<Vec<u8>> {
    let is_smaller = (1..=from.0).contains(&to.0) && (1..=from.1).contains(&to.1);
    let size = |(width, height): (u32, u32)| (width as usize, height as usize);
    if is_smaller { shrink::shrink(size(from), size(to), row) } else { None }
}
