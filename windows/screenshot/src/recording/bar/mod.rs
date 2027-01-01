//! The controls of a recording. Before it begins they say what will be in the movie, and afterwards how long it is and
//! how to end it. The tools for drawing are on another bar of the same kind.

#[cfg(windows)]
mod access;
#[cfg(windows)]
mod face;
#[cfg(windows)]
mod hands;
#[cfg(windows)]
mod icons;
mod items;
mod layout;
mod placing;
#[cfg(windows)]
mod wave;
#[cfg(windows)]
mod window;

#[cfg(windows)]
pub use self::face::{RED, hint};
#[cfg(windows)]
pub use self::hands::Deed;
pub use self::items::Palette;
#[cfg(windows)]
pub use self::items::{Button, Course, controls, finishing, name_of, offer, tools};
#[cfg(windows)]
pub use self::placing::{Side, beside, in_the_corner, in_the_middle};
#[cfg(windows)]
pub use self::window::{Bar, Stand};
