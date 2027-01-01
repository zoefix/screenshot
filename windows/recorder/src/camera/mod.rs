//! Shows what a camera sees, in a window of its own.

#[cfg(windows)]
mod devices;
mod drawing;
#[cfg(windows)]
mod feed;
#[cfg(windows)]
mod menu;
#[cfg(windows)]
mod panel;
mod picture;
mod place;
#[cfg(windows)]
mod sheet;
mod spring;
mod texts;
#[cfg(windows)]
mod window;

#[cfg(windows)]
pub use devices::cameras;
pub use texts::Texts;
#[cfg(windows)]
pub use window::Camera;
