//! Makes something else of a movie: a part of it, faster, smaller, with something around it, or in another format.
//!
//! Everything that can be decided by numbers alone is in modules that know nothing about Windows: which pictures belong
//! to the result and when, its sizes and bits, how sounds are mixed, and how MP4 files are put together. What needs
//! Media Foundation and the graphics card is in `system`.

// Without Windows nobody uses most of it, but its tests run everywhere.
#![cfg_attr(not(windows), allow(dead_code))]

mod container;
mod estimate;
mod footage;
mod pace;
mod plan;
mod service;
mod shape;
mod sound;
mod span;
mod strip;
mod surround;
#[cfg(windows)]
mod system;
mod trouble;

use std::io::{self, BufRead, Write};

/// Answers every `ToExport` that comes in until there are no more.
pub fn serve(input: &mut (impl BufRead + Send), output: &mut (impl Write + Send)) -> io::Result<()> {
    #[cfg(windows)]
    let mut maker = system::Workshop::default();
    #[cfg(not(windows))]
    let mut maker = service::Nobody;
    service::serve(input, output, &mut maker)
}
