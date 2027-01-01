//! What all windows have in common when they tell a screen reader or another aid what is in them. What is in a window
//! is the business of the window.

pub mod marks;
mod numbers;
#[cfg(windows)]
mod voice;
#[cfg(windows)]
mod window;

#[cfg(windows)]
pub use numbers::{kind_of, number};
#[cfg(windows)]
pub use voice::Voice;
#[cfg(windows)]
pub use window::{ASKED, asked, patience, place, place_of};
