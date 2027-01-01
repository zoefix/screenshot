//! A long image: picture after picture of something that scrolls goes to the encoder, which puts them together in a
//! file. This is the one job that goes on for many messages. It ends when somebody wants the image, or has gone.

mod client;
mod service;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};

pub use self::client::{LongFinished, LongImage};
pub(super) use self::service::serve;
use super::Problem;
use crate::look::OutputLook;

/// The pixels so far, in the folder of the image. The stitcher deletes them in the end.
const ROLL: &str = "roll";

/// What all pictures have in common.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Frames {
    pub width: u32,
    pub height: u32,
    /// To the right instead of down.
    pub is_sideways: bool,
    /// Pixels per point.
    pub scale: f64,
}

/// What has become of a picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Growth {
    /// There was something new at the end of it.
    Appended,
    /// Nothing has moved, or it went back.
    Unchanged,
    /// It has nothing in common with those before, but the next ones may fit again.
    Lost,
    /// The image cannot get any longer.
    Full,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Progress {
    pub growth: Growth,
    /// Of the image so far, in pixels along the way.
    pub length: u32,
    /// Where the last picture that fitted begins in it.
    pub position: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", rename_all_fields = "camelCase")]
enum Turn {
    /// Behind it come the pixels of the next picture. `preview` is the room for all of the image in small.
    Add { preview: (u32, u32) },
    /// Nothing has changed since the last picture for a while, so the end of the image may look like that.
    Settle { preview: (u32, u32) },
    /// There are no more. Behind it comes the file with the picture behind the image, which may be empty.
    Finish { look: Box<OutputLook>, is_reduced: bool, picture: u64, card: (u32, u32), preview: (u32, u32) },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "kebab-case", rename_all_fields = "camelCase")]
enum Reply {
    Ready,
    /// Behind it come the pixels of the image in small, if there is something new to see.
    Added {
        progress: Progress,
        preview: Option<(u32, u32)>,
    },
    /// Behind it come the pixels for the card, and a PNG with the beginning of the image in small.
    Finished {
        size: (u32, u32),
        original: (u32, u32),
        has_bitmap: bool,
        card: (u32, u32),
        preview: u64,
    },
    /// The same, with what has become of the image if its end is another one now.
    Settled {
        progress: Option<Progress>,
        preview: Option<(u32, u32)>,
    },
    Failed {
        problem: Problem,
    },
}
