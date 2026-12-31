//! Finds and installs new versions of the app.
//!
//! - `check` tells whether there is one.
//! - `install` gets it, and starts its setup.
//! - `prepare`, `replace`, `restore`, `close` and `tidy` are for the setup. All but the last want the folder of the
//!   app.

#![cfg_attr(windows, windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]

mod place;
mod problem;
mod report;
#[cfg(windows)]
mod setup;
#[cfg(windows)]
mod system;
mod update;

/// Of the app, from the file `VERSION`.
pub const VERSION: &str = env!("SCREENSHOT_VERSION");

#[cfg(windows)]
fn main() -> std::process::ExitCode {
    use std::path::PathBuf;
    use std::time::Duration;

    /// Nobody has asked for anything that this program can do.
    const NOTHING: u8 = 2;

    system::limit_libraries();
    let mut arguments = std::env::args_os().skip(1);
    let order = arguments.next().unwrap_or_default();
    let folder = arguments.next().map(PathBuf::from).filter(|folder| folder.is_absolute());
    let code = match (order.to_str(), folder) {
        (Some("check"), None) => answer(|report| report.say(&update::check()?).map_err(Into::into)),
        (Some("install"), None) => answer(update::install),
        (Some("prepare"), Some(app)) => setup::prepare(&app),
        (Some("replace"), Some(app)) => setup::replace(&app),
        (Some("restore"), Some(app)) => setup::restore(&app),
        (Some("close"), Some(app)) => setup::close(&app),
        // As long as somebody may leave the last page of the setup open.
        (Some("tidy"), None) => setup::tidy(Duration::from_secs(60)),
        _ => NOTHING,
    };
    code.into()
}

/// Does what the app has asked for, and tells it if that did not work.
#[cfg(windows)]
fn answer(work: impl FnOnce(&mut report::Report<std::io::Stdout>) -> Result<(), update::Failure>) -> u8 {
    use std::io::Write;
    use std::time::Duration;

    // Usually there is nothing, but the last update may have been in the way of its own remains.
    setup::tidy(Duration::ZERO);
    let mut report = report::Report::new(std::io::stdout());
    let Err(update::Failure { news, trouble }) = work(&mut report) else { return 0 };
    // Nobody reads this unless somebody starts the program by hand.
    let _ = writeln!(std::io::stderr(), "{trouble}");
    let (news, problem) = (news.map(|news| *news), trouble.problem.key().to_owned());
    let _ = report.say(&screenshot_settings::UpdateState::Failed { news, problem });
    1
}

/// What does not need Windows runs its tests on every system.
#[cfg(not(windows))]
fn main() {}
