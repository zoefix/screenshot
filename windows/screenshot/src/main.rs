//! Screenshot for Windows, the part that stays open.

#![cfg_attr(windows, windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]

#[cfg(windows)]
mod app;
mod candidates;
#[cfg(windows)]
mod canvas;
mod commands;
#[cfg(windows)]
mod desktop_icons;
#[cfg(windows)]
mod diagnose;
#[cfg(windows)]
mod floating;
#[cfg(windows)]
mod freeze;
mod geometry;
mod history;
#[cfg(windows)]
mod home;
#[cfg(windows)]
mod keyboard;
#[cfg(windows)]
mod monitors;
#[cfg(windows)]
mod notice;
#[cfg(windows)]
mod output;
#[cfg(windows)]
mod overlay;
#[cfg(windows)]
mod pasting;
mod pin;
#[cfg(windows)]
mod reading;
#[cfg(windows)]
mod recorder;
mod recording;
#[cfg(windows)]
mod report;
#[cfg(windows)]
mod resident;
mod scrolling;
mod selection;
#[cfg(windows)]
mod source;
#[cfg(windows)]
mod studio;
#[cfg(windows)]
mod texts;
#[cfg(windows)]
mod thumbnail;
mod translation;

/// Of the app, from the file `VERSION`.
pub const VERSION: &str = env!("SCREENSHOT_VERSION");

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    use std::process::ExitCode;

    resident::limit_libraries();
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let result = match arguments.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["--diagnose", ref wishes @ ..] => diagnose::run(wishes),
        ["--watched", folder, ref wishes @ ..] => watched(folder, wishes),
        ["--fields"] => recording::serve(),
        ref arguments => open(arguments),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            println!("failed: {error}");
            ExitCode::FAILURE
        }
    }
}

/// The program as people use it.
#[cfg(windows)]
fn open(arguments: &[&str]) -> Result<(), String> {
    use commands::Command;
    use resident::instance;

    let command = arguments.iter().find_map(|argument| Command::from_argument(argument));
    let is_at_login = arguments.contains(&"--at-login");
    if instance::is_second() {
        // Whoever opens the app once more wants to see something of it.
        if let Some(command) = command.or((!is_at_login).then_some(Command::Settings)) {
            instance::hand_over(command);
        }
        return Ok(());
    }
    if command == Some(Command::Quit) {
        return Ok(());
    }
    let home = home::Home::of_user().ok_or("the folders of the user are unknown")?;
    let setup = app::Setup::from_arguments(arguments);
    app::run(app::Start {
        report: report::Report::new(false),
        home,
        is_plain: false,
        is_check: false,
        leaves_clipboard: false,
        first: command,
        is_by_hand: !is_at_login && setup.is_none(),
        setup,
    })
    .map_err(|error| error.to_string())
}

/// The program as the check uses it, which keeps everything in a folder of its own.
#[cfg(windows)]
fn watched(folder: &str, wishes: &[&str]) -> Result<(), String> {
    app::run(app::Start {
        report: report::Report::new(true),
        home: home::Home::within(folder.as_ref()),
        is_plain: wishes.contains(&"--plain"),
        is_check: true,
        leaves_clipboard: wishes.contains(&"--without-clipboard"),
        first: None,
        is_by_hand: false,
        setup: None,
    })
    .map_err(|error| error.to_string())
}

/// What needs no window runs its tests on every system.
#[cfg(not(windows))]
fn main() {}
