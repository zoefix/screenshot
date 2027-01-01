//! What this program and `screenshot-encoder.exe` have in common: how they talk, and what the second one does. Only the
//! two of them need this.

mod long;
mod message;
mod program;
mod service;
mod system;

pub use self::long::{Frames, Growth, LongFinished, LongImage, Progress};
pub use self::program::Program;
pub use self::service::serve;
pub use self::system::{Extent, Fit, Line, NoSystem, Problem, System};
pub use crate::picture::Picture;
pub use crate::profile::srgb as srgb_profile;

pub(crate) use self::message::{Answer, Job, Wants};
#[cfg(test)]
pub(crate) use self::message::{Reply, receive_reply, send};
pub(crate) use self::program::Encoder;
