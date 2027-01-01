//! Reads what is written in pictures, in a process of its own that gives all memory back when it ends.
//!
//! Pictures come in over the standard input, and what is written in them goes out over the standard output. How that
//! works is in `screenshot-reading`. The models are in the folder `Models` next to the program.
//!
//! With `--translate` it is there for one translation: it asks a service for the words and writes them into the
//! picture, as `screenshot-translation` says. Without that it has no way to the network.

#![cfg_attr(windows, windows_subsystem = "windows")]

mod codes;
mod engine;
mod finding;
mod lines;
mod net;
mod pixels;
mod system;
mod tiles;
mod translation;
mod trouble;

use std::env;
use std::io::{self, BufReader};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Duration;

use screenshot_confinement::confine;
use screenshot_reading::reader::serve;
use screenshot_translation::ARGUMENT;

use crate::engine::Engine;

/// Whoever asks ends this process long before, unless they have forgotten it.
const REST: Duration = Duration::from_secs(60);

fn main() -> ExitCode {
    let translates = env::args_os().nth(1).is_some_and(|argument| argument == ARGUMENT);
    if !system::is_prepared() || (translates && !translation::is_prepared()) || confine().is_err() {
        return ExitCode::FAILURE;
    }
    let Some(models) = models() else { return ExitCode::FAILURE };
    let result = if translates { translation::serve(&models) } else { read(&models) };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        // Nobody hears the answers any more.
        Err(_) => ExitCode::FAILURE,
    }
}

fn read(models: &Path) -> io::Result<()> {
    let open = || Engine::open(models).inspect_err(|trouble| eprintln!("{trouble}")).ok();
    serve(BufReader::new(io::stdin()), io::stdout(), open, REST)
}

fn models() -> Option<PathBuf> {
    Some(env::current_exe().ok()?.with_file_name("Models"))
}
