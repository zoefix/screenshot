//! Turning pictures into the stream of a movie.

mod catalogue;
mod encoder;
mod format;
mod media;
mod settings;
mod worker;

pub use catalogue::encoders;
pub use encoder::{Encoded, Encoder};
pub use format::Format;
pub use media::{blob, empty_sample, read, write};
pub use worker::Running;
