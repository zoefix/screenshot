//! Writes translations where the originals were in a picture, as large, as heavy and as colorful as those.
//!
//! Everything is measured before anything changes: what the letters on the screen look like (`measured`), which texts
//! belong together (`families`, `alignment`), and how far each of them may reach (`room`, `space`). Then the originals
//! go, each from the part of the picture that is around it (`erased`), and the translations take their places
//! (`setting`, `columns`). What comes out are small pictures with nothing in them but what has changed (`patch`,
//! `atlas`).
//!
//! All of this is the same on every system. What only the fonts know comes from `Fonts`, which is DirectWrite on
//! Windows and something made up in the tests.

mod alignment;
mod atlas;
mod breaker;
mod colors;
mod columns;
mod erased;
mod families;
mod fonts;
mod frame;
mod glow;
mod hand;
mod languages;
mod letterer;
mod measured;
mod outline;
mod page;
mod patch;
mod reference;
mod room;
mod scribe;
mod setting;
mod shelves;
mod space;
#[cfg(test)]
mod stand_in;
mod style;
mod system;
mod waiting;

pub use self::fonts::{Cluster, Family, Font, Fonts, Line, Piece, Strip};
pub use self::frame::{Frame, Part};
pub use self::letterer::{BlockLook, DirectWrite};
pub use self::system::SystemFonts;
