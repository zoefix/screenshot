//! The conversation with the program while it records, or while it keeps the last seconds of a screen.

use std::collections::BTreeMap;
use std::io::{BufReader, ErrorKind, Read};
use std::process::ChildStdout;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use screenshot_recording::{FromRecorder, ToRecorder};
use screenshot_settings::{read_message, write_message};

use super::{see_off, start};

/// How long it may take to finish a movie after nobody has asked for anything any more, and to end after its last word.
const FINISHING: Duration = Duration::from_secs(20);
const ENDING: Duration = Duration::from_secs(5);
/// No picture of a movie in small is larger, in pixels.
const LARGEST_POSTER: u32 = 4096;

/// What it is started for.
#[derive(Debug)]
pub enum Purpose {
    /// A movie. The texts are those in the menu of the camera, with their keys.
    Record { texts: BTreeMap<&'static str, &'static str> },
    /// The last seconds of a screen.
    Replay,
}

impl Purpose {
    fn arguments(&self) -> Vec<String> {
        match self {
            Self::Record { texts } => {
                let mut line = Vec::new();
                let _ = write_message(&mut line, texts);
                let texts = String::from_utf8(line).unwrap_or_default();
                vec!["--record".to_owned(), "--texts".to_owned(), texts.trim_end().to_owned()]
            }
            Self::Replay => vec!["--replay".to_owned()],
        }
    }
}

/// What the others get to hear of it.
#[derive(Debug)]
pub enum Told {
    /// With `Finished` come the pixels of a picture of the movie in small: BGRA, without gaps.
    Said(FromRecorder, Vec<u8>),
    /// It has ended, or it has never begun. Comes last, and always.
    Gone,
}

#[derive(Debug)]
pub struct Client {
    /// None is the same for all of them.
    pub id: u32,
    /// None when nobody wants anything any more.
    sender: Option<Sender<ToRecorder>>,
}

impl Client {
    /// Starts the program, for which nobody has to wait. `tell` gets everything that it says, on another thread.
    pub fn start(purpose: Purpose, tell: impl Fn(u32, Told) + Send + 'static) -> Self {
        static LAST: AtomicU32 = AtomicU32::new(0);
        let id = LAST.fetch_add(1, Ordering::Relaxed) + 1;
        let (sender, messages) = mpsc::channel::<ToRecorder>();
        thread::spawn(move || {
            let Ok((child, mut input, output)) = start(&purpose.arguments()) else { return tell(id, Told::Gone) };
            let child = Arc::new(Mutex::new(child));
            let same = Arc::clone(&child);
            thread::spawn(move || {
                listen(output, |message, pixels| tell(id, Told::Said(message, pixels)));
                // Its files are free once it has really ended.
                see_off(&same, ENDING);
                tell(id, Told::Gone);
            });
            let _ = messages.into_iter().try_for_each(|message| write_message(&mut input, &message));
            // That is how it gets to know that it can end.
            drop(input);
            see_off(&child, FINISHING);
        });
        Self { id, sender: Some(sender) }
    }

    pub fn say(&self, message: ToRecorder) {
        // It has ended if nobody takes this, and that is told in another way.
        if let Some(sender) = &self.sender {
            let _ = sender.send(message);
        }
    }

    /// Nobody wants anything any more. It ends by itself, or is ended after a while, and both are told.
    pub fn let_go(&mut self) {
        self.sender = None;
    }
}

/// Until it has nothing more to say.
fn listen(output: ChildStdout, tell: impl Fn(FromRecorder, Vec<u8>)) {
    let mut output = BufReader::new(output);
    loop {
        match read_message(&mut output) {
            Ok(Some(message)) => {
                let Some(length) = bytes_behind(&message) else { return };
                let mut pixels = vec![0; length];
                if output.read_exact(&mut pixels).is_err() {
                    return;
                }
                tell(message, pixels);
            }
            // A message of another version. The next one may make sense again.
            Err(error) if error.kind() == ErrorKind::InvalidData => {}
            Ok(None) | Err(_) => return,
        }
    }
}

/// How many bytes follow a message, or nothing if that makes no sense.
fn bytes_behind(message: &FromRecorder) -> Option<usize> {
    let FromRecorder::Finished { poster: (width, height), .. } = *message else { return Some(0) };
    let is_possible = width <= LARGEST_POSTER && height <= LARGEST_POSTER;
    is_possible.then_some(width as usize * height as usize * 4)
}

#[cfg(test)]
mod tests {
    use screenshot_recording::{Ending, Recorded};

    use super::*;

    #[test]
    fn nobody_waits_for_an_impossible_picture() {
        let finished = |poster| FromRecorder::Finished {
            movie: Recorded {
                file: String::new(),
                seconds: 1.0,
                bytes: 1,
                width: 2,
                height: 2,
                sounds: Vec::new(),
                lost: 0,
            },
            ending: Ending::Asked,
            poster,
        };
        assert_eq!(bytes_behind(&finished((320, 200))), Some(256_000));
        assert_eq!(bytes_behind(&finished((0, 0))), Some(0));
        assert_eq!(bytes_behind(&finished((u32::MAX, u32::MAX))), None);
        assert_eq!(bytes_behind(&FromRecorder::Started), Some(0));
    }

    #[test]
    fn the_texts_are_one_argument() {
        let texts = BTreeMap::from([("record.camera.mirrored", "左右相反 \"1\"")]);
        let arguments = Purpose::Record { texts }.arguments();
        assert_eq!(arguments, ["--record", "--texts", r#"{"record.camera.mirrored":"左右相反 \"1\""}"#]);
        assert_eq!(Purpose::Replay.arguments(), ["--replay"]);
    }
}
