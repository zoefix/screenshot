//! Screenshot for Windows, the part that stays open.

#![cfg_attr(windows, windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]

mod access;
mod address;
#[cfg(windows)]
mod app;
mod candidates;
#[cfg(windows)]
mod canvas;
mod commands;
mod contrast;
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
mod stride;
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
    // An address may have anything in it, and nothing of that must end the program.
    let arguments = std::env::args_os().skip(1).map(|argument| argument.to_string_lossy().into_owned());
    let arguments: Vec<String> = arguments.collect();
    let result = match arguments.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["--address", address] => visit(address),
        // A quote in an address would be the end of it, and the rest would become arguments. Nobody does what those
        // say.
        ["--address", ..] => Ok(()),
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
            instance::hand_over(command, app::parameter_for(None));
        }
        return Ok(());
    }
    if command == Some(Command::Quit) {
        return Ok(());
    }
    let setup = app::Setup::from_arguments(arguments);
    run(app::Start { first: command, is_by_hand: !is_at_login && setup.is_none(), setup, ..start_of_user()? })
}

/// Somebody has opened an address, maybe from a web page. Whatever it asks for goes to the program that is open
/// already, or to this one.
#[cfg(windows)]
fn visit(address: &str) -> Result<(), String> {
    use resident::instance;

    let Some((command, seconds)) = address::read(address) else { return Ok(()) };
    if instance::is_second() {
        instance::hand_over(command, app::parameter_for(Some(seconds)));
        return Ok(());
    }
    run(app::Start { first: Some(command), guest: Some(seconds), ..start_of_user()? })
}

#[cfg(windows)]
fn start_of_user() -> Result<app::Start, String> {
    Ok(app::Start {
        report: report::Report::new(false),
        home: home::Home::of_user().ok_or("the folders of the user are unknown")?,
        is_plain: false,
        is_check: false,
        pretended: None,
        leaves_clipboard: false,
        first: None,
        guest: None,
        is_by_hand: false,
        setup: None,
    })
}

#[cfg(windows)]
fn run(start: app::Start) -> Result<(), String> {
    app::run(start).map_err(|error| error.to_string())
}

/// The program as the check uses it, which keeps everything in a folder of its own.
#[cfg(windows)]
fn watched(folder: &str, wishes: &[&str]) -> Result<(), String> {
    run(app::Start {
        report: report::Report::new(true),
        home: home::Home::within(folder.as_ref()),
        is_plain: wishes.contains(&"--plain"),
        is_check: true,
        pretended: wishes.contains(&"--high-contrast").then_some(contrast::Contrast::High),
        leaves_clipboard: wishes.contains(&"--without-clipboard"),
        first: None,
        guest: None,
        is_by_hand: false,
        setup: app::Setup::from_arguments(wishes),
    })
}

/// What needs no window runs its tests on every system.
#[cfg(not(windows))]
fn main() {}
