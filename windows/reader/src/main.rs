//! Reads what is written in pictures, in a process of its own that gives all memory back when it ends.
//!
//! Pictures come in over the standard input, and what is written in them goes out over the standard output. How that
//! works is in `screenshot-reading`. The models are in the folder `Models` next to the program.

#![cfg_attr(windows, windows_subsystem = "windows")]

mod codes;
mod engine;
mod finding;
mod lines;
mod net;
mod pixels;
mod system;
mod tiles;
mod trouble;

use std::env;
use std::io::{self, BufReader};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use screenshot_confinement::confine;
use screenshot_reading::reader::serve;

use crate::engine::Engine;

/// Whoever asks ends this process long before, unless they have forgotten it.
const REST: Duration = Duration::from_secs(60);

fn main() -> ExitCode {
    if !system::is_prepared() || confine().is_err() {
        return ExitCode::FAILURE;
    }
    let Some(models) = models() else { return ExitCode::FAILURE };
    let open = || Engine::open(&models).inspect_err(|trouble| eprintln!("{trouble}")).ok();
    match serve(BufReader::new(io::stdin()), io::stdout(), open, REST) {
        Ok(()) => ExitCode::SUCCESS,
        // Nobody hears the answers any more.
        Err(_) => ExitCode::FAILURE,
    }
}

fn models() -> Option<PathBuf> {
    Some(env::current_exe().ok()?.with_file_name("Models"))
}
