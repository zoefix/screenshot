//! Images that stay in front of everything until somebody closes them.
//!
//! Only what is on the screen is in memory: the pixels of each image wait in a file, and as many as can be seen are
//! made of them whenever its size has changed.

#[cfg(windows)]
mod access;
#[cfg(windows)]
mod board;
mod dark;
#[cfg(windows)]
mod hands;
mod looks;
#[cfg(windows)]
mod menu;
mod pose;
#[cfg(windows)]
mod reading;
#[cfg(windows)]
mod window;
#[cfg(windows)]
mod words;

#[cfg(windows)]
pub use self::board::{Board, Deed, New};
#[cfg(windows)]
pub use self::looks::{Wanted, has_margin};
#[cfg(windows)]
pub use self::pose::{Screen, fitting};
#[cfg(windows)]
pub use self::window::stretched;
#[cfg(windows)]
pub use self::words::beam;
