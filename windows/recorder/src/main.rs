//! Records the screen and sounds, and makes other files of movies, in a process that gives everything back when it ends.

#![cfg_attr(windows, windows_subsystem = "windows")]

use std::io;
use std::process::ExitCode;

fn main() -> ExitCode {
    let done = match std::env::args().nth(1).as_deref() {
        Some("--export") => screenshot_movie::serve(&mut io::BufReader::new(io::stdin()), &mut io::stdout()),
        _ => return ExitCode::from(2),
    };
    if done.is_ok() { ExitCode::SUCCESS } else { ExitCode::FAILURE }
}
