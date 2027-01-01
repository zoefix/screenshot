//! Everything about one block, next to it: the original, the translation, which can be changed, and what else can be done
//! with it.

#[cfg(windows)]
mod access;
#[cfg(windows)]
mod face;
#[cfg(windows)]
mod hands;
mod layout;
mod typed;
#[cfg(windows)]
mod window;

#[cfg(windows)]
pub use self::hands::Deed;
#[cfg(windows)]
pub use self::window::{BlockCard, Contents};
