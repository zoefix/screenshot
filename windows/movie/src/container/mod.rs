//! MP4 files, as far as it takes to copy pictures and sounds from one to another without touching them.

mod boxes;
mod read;
#[cfg(test)]
pub mod testing;
#[cfg(test)]
mod tests;
mod track;
mod write;

pub use self::read::read;
pub use self::track::{Content, Edit, Sample, Track};
pub use self::write::{Strand, write};
