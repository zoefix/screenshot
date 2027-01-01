//! Sounds: what the computer plays, and microphones.

#[cfg(windows)]
mod client;
#[cfg(windows)]
mod devices;
#[cfg(windows)]
mod listener;

#[cfg(windows)]
pub use devices::microphones;
#[cfg(windows)]
pub use listener::{Ear, Heard, Listener};
