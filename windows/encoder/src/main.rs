//! Draws and writes images in a process of its own, which gives all memory back when it ends.
//!
//! One job comes in over the standard input, and the answer goes out over the standard output. Files only ever go into
//! the folder that the program is started in. Everything that needs no library of the system is in `screenshot-output`,
//! and is tested there.

#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
mod letters;
#[cfg(windows)]
mod reading;
#[cfg(windows)]
mod system;
#[cfg(windows)]
mod writing;

use std::io;
use std::path::Path;
use std::process::ExitCode;

use screenshot_output::encoder::serve;

#[cfg(windows)]
use crate::system::prepared;

/// Other systems have nothing of what this program is for, but it can be tested there.
#[cfg(not(windows))]
fn prepared() -> Option<screenshot_output::encoder::NoSystem> {
    Some(screenshot_output::encoder::NoSystem)
}

fn main() -> ExitCode {
    let Some(system) = prepared() else { return ExitCode::FAILURE };
    match serve(&mut io::stdin().lock(), &mut io::stdout().lock(), &system, Path::new("")) {
        Ok(()) => ExitCode::SUCCESS,
        // Whoever has asked sees that there is no answer.
        Err(_) => ExitCode::FAILURE,
    }
}
