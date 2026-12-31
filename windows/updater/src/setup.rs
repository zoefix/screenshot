//! What the setup cannot do in its own language. It starts this program for that, and gets a number back. `Setup.iss`
//! knows the same ones.

use std::io::{self, Write};
use std::path::Path;
use std::thread::sleep;
use std::time::{Duration, Instant};

use crate::place::Place;
use crate::system::{clear_workspaces, quit};

const DONE: u8 = 0;
const FAILED: u8 = 1;
const BUSY: u8 = 3;
/// Is added when the app was open before, and has to be opened again.
const WAS_OPEN: u8 = 10;

const PATIENCE: Duration = Duration::from_secs(5);

/// Makes room for a new version.
pub fn prepare(app: &Path) -> u8 {
    let place = Place::new(app, PATIENCE);
    // Usually the app stays open until the new version is complete.
    if place.is_torn() { while_closed(app, || place.prepare()) } else { answer(place.prepare()) }
}

/// Puts the new version in the place of the old one.
pub fn replace(app: &Path) -> u8 {
    while_closed(app, || Place::new(app, PATIENCE).replace())
}

/// Brings the old version back, because the setup could not do the rest of its work.
pub fn restore(app: &Path) -> u8 {
    let place = Place::new(app, PATIENCE);
    // As long as it has not been touched, it may stay open.
    if place.is_replaced() { while_closed(app, || place.restore()) } else { answer(place.restore()) }
}

/// Closes the app for the uninstaller, and clears away what an update may have left.
pub fn close(app: &Path) -> u8 {
    while_closed(app, || Place::new(app, PATIENCE).prepare()) % WAS_OPEN
}

/// Deletes what an update leaves behind: the old version, and the installer, which is still running when the setup asks
/// for this.
pub fn tidy(patience: Duration) -> u8 {
    let deadline = Instant::now() + patience;
    loop {
        if discard_old_version().is_ok() & clear_workspaces() {
            return DONE;
        }
        if Instant::now() >= deadline {
            return FAILED;
        }
        sleep(Duration::from_millis(500));
    }
}

fn discard_old_version() -> io::Result<()> {
    let program = std::env::current_exe()?;
    program.parent().map_or(Ok(()), |app| Place::new(app, Duration::ZERO).discard())
}

/// Closes the app before its files move. Nobody can open it until that is done.
fn while_closed(app: &Path, work: impl FnOnce() -> io::Result<()>) -> u8 {
    let (code, was_open) = match quit(app) {
        // `quiet` has to stay until the work is done.
        Ok(quiet) => (answer(work()), quiet.was_open),
        Err(busy) => (BUSY, busy.was_open),
    };
    if was_open { code + WAS_OPEN } else { code }
}

/// The reason is for the log of the setup.
fn answer(result: io::Result<()>) -> u8 {
    let Err(error) = result else { return DONE };
    let _ = writeln!(io::stderr(), "{error}");
    FAILED
}
