//! Questions with a single answer.

use std::io::{self, BufReader, ErrorKind};
use std::path::Path;
use std::process::ChildStdout;
use std::sync::Mutex;
use std::time::Duration;

use screenshot_recording::{Devices, Recorded};
use screenshot_settings::read_message;

use super::{see_off, start};

const ENDING: Duration = Duration::from_secs(10);

/// `read` finds the answer in what the program prints.
fn ask<T>(
    arguments: &[String],
    read: impl FnOnce(&mut BufReader<ChildStdout>) -> io::Result<Option<T>>,
) -> io::Result<T> {
    let (child, input, output) = start(arguments)?;
    let answer = read(&mut BufReader::new(output));
    drop(input);
    see_off(&Mutex::new(child), ENDING);
    answer?.ok_or_else(|| ErrorKind::UnexpectedEof.into())
}

/// The microphones and cameras that are connected right now. None if nobody can tell.
pub fn devices() -> Devices {
    ask(&["--devices".to_owned()], read_message).unwrap_or_default()
}

/// Makes a movie whole that was left behind by a sudden end.
pub fn repair(movie: &Path) -> io::Result<Recorded> {
    ask(&["--repair".to_owned(), movie.to_string_lossy().into_owned()], read_message)
}
