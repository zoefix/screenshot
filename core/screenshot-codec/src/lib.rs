//! Encoders for finished images and for animations.

mod alpha;
mod animation;
mod png;
mod webp;

use std::fmt;

use screenshot_image::InvalidArgument;

pub use self::animation::{Animation, AnimationFormat};
pub use self::png::{PngOptions, encode_png};
pub use self::webp::{WebpOptions, encode_webp};

/// Color profiles have a few kilobytes, the largest of them a few megabytes.
const MAX_PROFILE: usize = 1 << 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EncodeError {
    InvalidArgument,
    /// The compressor gave up, most likely for want of memory.
    Failed,
}

impl fmt::Display for EncodeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::InvalidArgument => "invalid argument",
            Self::Failed => "encoding failed",
        })
    }
}

impl std::error::Error for EncodeError {}

impl From<InvalidArgument> for EncodeError {
    fn from(_: InvalidArgument) -> Self {
        Self::InvalidArgument
    }
}
