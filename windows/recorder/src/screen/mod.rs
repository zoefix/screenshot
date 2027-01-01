//! Pictures of a display or a window.

#[cfg(windows)]
mod canvas;
#[cfg(windows)]
mod display;
#[cfg(windows)]
mod duplicate;
#[cfg(windows)]
mod painter;
mod pointer;
#[cfg(windows)]
mod service;
#[cfg(windows)]
mod source;

#[cfg(windows)]
pub use source::{Screen, Shot, display_of, do_without_service};
