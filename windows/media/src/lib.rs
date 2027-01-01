//! What the one that records and the one that makes other files of a movie have in common: the graphics device, the
//! encoders of the system, and the file.
//!
//! All times are in units of 100 nanoseconds, and those of a movie count from its beginning. Whatever needs nothing of
//! Windows is tested on every system.

// Without Windows nobody uses most of it, but its tests run everywhere.
#![cfg_attr(not(windows), allow(dead_code, unused_imports))]

mod attempts;
pub mod clock;
#[cfg(windows)]
mod developer;
mod disk;
#[cfg(windows)]
mod engine;
mod failure;
mod film;
mod fitting;
#[cfg(windows)]
mod graphics;
#[cfg(windows)]
mod keeper;
mod lane;
#[cfg(windows)]
mod movie_writer;
mod plan;
mod planes;
#[cfg(windows)]
mod poster;
mod ring;
#[cfg(windows)]
mod shared;
mod sound;
#[cfg(windows)]
mod sound_writer;
#[cfg(windows)]
mod system;
#[cfg(windows)]
mod video;

pub use failure::{At, Failure, Outcome};
pub use film::{Rescued, repair, rescue};
pub use fitting::Area;
pub use plan::{Moment, Plan, RATE, Written};
pub use planes::{Nv12, develop};

#[cfg(windows)]
pub use developer::Developer;
#[cfg(windows)]
pub use graphics::{Graphics, Locked, has_card};
#[cfg(windows)]
pub use keeper::{Clip, Keeper};
#[cfg(windows)]
pub use movie_writer::{MovieWriter, can_write};
#[cfg(windows)]
pub use poster::Poster;
#[cfg(windows)]
pub use sound_writer::SoundWriter;
#[cfg(windows)]
pub use system::{System, Urgent, come_first, is_available};

/// Other systems have nothing of what this is for.
#[cfg(not(windows))]
pub fn is_available() -> bool {
    false
}
