//! Other files of a movie, and what is known about one. Each takes a program of its own, and may take its time.

use std::io::{BufReader, Error, ErrorKind, Read};
use std::path::Path;
use std::sync::Mutex;
use std::time::Duration;

use screenshot_recording::{FromExport, MovieAbout, MovieJob, Problem, ToExport};
use screenshot_settings::{read_message, write_message};

use super::{see_off, start};

const ENDING: Duration = Duration::from_secs(5);
/// More than any strip of small pictures has, in bytes.
const LARGEST_STRIP: u64 = 1 << 28;

fn broken(error: &Error) -> Problem {
    Problem::Other { detail: error.kind().to_string() }
}

/// Asks for something, and hears the answers until `hear` has got what it wants.
fn converse<T>(
    order: &ToExport,
    mut hear: impl FnMut(FromExport, &mut dyn Read) -> Option<Result<T, Problem>>,
) -> Result<T, Problem> {
    let (child, mut input, output) = start(&["--export".to_owned()]).map_err(|error| broken(&error))?;
    let child = Mutex::new(child);
    let mut output = BufReader::new(output);
    let result = write_message(&mut input, order).map_err(|error| broken(&error)).and_then(|()| {
        loop {
            match read_message(&mut output) {
                Ok(Some(message)) => {
                    if let Some(result) = hear(message, &mut output) {
                        return result;
                    }
                }
                Err(error) if error.kind() == ErrorKind::InvalidData => {}
                Ok(None) => return Err(broken(&ErrorKind::UnexpectedEof.into())),
                Err(error) => return Err(broken(&error)),
            }
        }
    });
    // As long as it can hear something, it waits for the next order.
    drop(input);
    see_off(&child, ENDING);
    result
}

/// Makes another file of a movie. `target` must not exist. `tell` hears how far it is, from 0 to 1.
pub fn convert(source: &Path, target: &Path, job: MovieJob, mut tell: impl FnMut(f64)) -> Result<(), Problem> {
    let order = ToExport::Export { source: source.to_owned(), target: target.to_owned(), job, picture: None };
    converse(&order, |message, _| match message {
        FromExport::Progress { share } => {
            tell(if share.is_finite() { share.clamp(0.0, 1.0) } else { 0.0 });
            None
        }
        FromExport::Done { .. } => Some(Ok(())),
        FromExport::Failed { problem, .. } => Some(Err(problem)),
        _ => None,
    })
}

/// What a movie is like, and some pictures of it in small, evenly spaced: how many there are, how many pixels they have
/// across and down, and the pixels of all of them as BGRA.
#[derive(Debug)]
pub struct Insight {
    pub about: MovieAbout,
    pub strip: (u32, u32, u32),
    pub pixels: Vec<u8>,
}

/// `strip` is how many pictures there should be, and how many pixels each of them may have.
pub fn look_into(movie: &Path, strip: (u32, u32, u32)) -> Result<Insight, Problem> {
    let order = ToExport::Open { source: movie.to_owned(), strip };
    converse(&order, |message, output| match message {
        FromExport::About { movie: about, strip } => {
            let (count, width, height) = strip;
            let length =
                [count, width, height, 4].into_iter().try_fold(1_u64, |all, side| all.checked_mul(side.into()));
            let Some(length) = length.filter(|&length| length <= LARGEST_STRIP) else {
                return Some(Err(broken(&ErrorKind::InvalidData.into())));
            };
            let mut pixels = vec![0; length as usize];
            let read = output.read_exact(&mut pixels).map_err(|error| broken(&error));
            Some(read.map(|()| Insight { about, strip, pixels }))
        }
        FromExport::Failed { problem, .. } => Some(Err(problem)),
        _ => None,
    })
}
