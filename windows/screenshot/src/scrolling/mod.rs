//! Long images: somebody scrolls, or the page turns by itself, and what comes into sight is put together.
//!
//! The pictures go from a thread of their own to the process of the encoder, which has all of the image in a file. What
//! is here is only the small picture on the panel.

#[cfg(windows)]
mod access;
#[cfg(windows)]
mod desktop;
#[cfg(windows)]
mod face;
mod layout;
#[cfg(windows)]
mod panel;
#[cfg(windows)]
mod pictures;
#[cfg(windows)]
mod roll;
mod state;
mod turning;
#[cfg(windows)]
mod worker;

#[cfg(windows)]
pub use self::desktop::is_out_of_reach;
#[cfg(windows)]
pub use self::pictures::Inbox;
#[cfg(windows)]
pub use self::roll::{Roll, Start, Wish};
#[cfg(windows)]
pub use self::worker::{News, Work};

/// The time in seconds, for everything that happens here.
#[cfg(windows)]
fn seconds() -> f64 {
    use crate::report::{milliseconds, now};

    milliseconds(0, now()) / 1000.0
}
