//! Records the screen and sounds, and makes other files of movies, in a process that gives everything back when it
//! ends.
//!
//! - `--record` makes movies, and shows the camera. `--texts` and an object of JSON may follow, with what its menu
//!   says.
//! - `--replay` keeps the last seconds.
//! - `--export` makes other files of movies.
//! - `--devices` prints the microphones and cameras.
//! - `--repair` and a file make a movie whole that was left behind.
//!
//! With `--plain` at the end it does without the capture service, as on systems that do not have it.
//!
//! What goes in and comes out is in `screenshot-recording`.

#![cfg_attr(windows, windows_subsystem = "windows")]
// Without Windows nobody uses most of it, but its tests run everywhere.
#![cfg_attr(not(windows), allow(dead_code, unused_imports))]

mod answers;
#[cfg(windows)]
mod awake;
mod bell;
mod camera;
#[cfg(windows)]
mod flow;
mod hearing;
mod job;
mod level;
mod line;
mod messages;
mod names;
mod pace;
#[cfg(windows)]
mod recording;
#[cfg(windows)]
mod replay;
mod screen;
#[cfg(windows)]
mod serving;
mod space;
mod timeline;

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    use std::io::Write;
    use std::path::Path;
    use std::process::ExitCode;

    /// Nobody has asked for anything that this program can do.
    const NOTHING: u8 = 2;

    limit_libraries();
    let arguments: Vec<_> = std::env::args_os().skip(1).collect();
    // The file may have any name, but everything else is text.
    let mut words: Vec<_> = arguments.iter().map(|argument| argument.to_str().unwrap_or_default()).collect();
    if words.pop_if(|word| *word == "--plain").is_some() {
        screen::do_without_service();
    }
    let done = match words[..] {
        ["--record"] => serving::record(camera::Texts::default()),
        ["--record", "--texts", texts] => serving::record(camera::Texts::read(texts)),
        ["--replay"] => serving::replay(),
        ["--export"] => answers::export(),
        ["--devices"] => answers::devices(),
        ["--repair", _] => answers::repair(Path::new(&arguments[1])),
        _ => return ExitCode::from(NOTHING),
    };
    let Err(failure) = done else { return ExitCode::SUCCESS };
    // Nobody reads this unless somebody starts the program by hand.
    let _ = writeln!(std::io::stderr(), "{failure}");
    ExitCode::FAILURE
}

/// Libraries that are loaded later come from the system's folder, too, and not from wherever the program is.
#[cfg(windows)]
fn limit_libraries() {
    use windows::Win32::System::LibraryLoader::{LOAD_LIBRARY_SEARCH_SYSTEM32, SetDefaultDllDirectories};

    // SAFETY: Only sets where to look.
    let _ = unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) };
}

/// What does not need Windows runs its tests on every system.
#[cfg(not(windows))]
fn main() {}
