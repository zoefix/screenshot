//! What to see of a translation, who has made it, and what to do with it: pieces of glass next to the picture.

#[cfg(windows)]
mod access;
#[cfg(windows)]
mod face;
#[cfg(windows)]
mod hands;
mod layout;
#[cfg(windows)]
mod spinner;
#[cfg(windows)]
mod window;

pub use self::layout::{Button, State};
#[cfg(windows)]
pub use self::window::{Bar, Stand};
