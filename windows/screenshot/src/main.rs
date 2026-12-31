//! Screenshot for Windows, the part that stays open.

#![cfg_attr(windows, windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]

#[cfg(windows)]
mod app;
#[cfg(windows)]
mod canvas;
#[cfg(windows)]
mod diagnose;
#[cfg(windows)]
mod freeze;
mod geometry;
#[cfg(windows)]
mod monitors;
#[cfg(windows)]
mod output;
#[cfg(windows)]
mod overlay;
#[cfg(windows)]
mod report;
#[cfg(windows)]
mod resident;
mod selection;
#[cfg(windows)]
mod texts;

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    use std::process::ExitCode;

    resident::limit_libraries();
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let result = match arguments.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["--diagnose", ref wishes @ ..] => diagnose::run(wishes),
        ["--watched", ref wishes @ ..] => {
            app::run(report::Report::new(true), wishes.contains(&"--plain")).map_err(|error| error.to_string())
        }
        _ => app::run(report::Report::new(false), false).map_err(|error| error.to_string()),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            println!("failed: {error}");
            ExitCode::FAILURE
        }
    }
}

/// The selection is the same everywhere, so its tests run on every system.
#[cfg(not(windows))]
fn main() {}
