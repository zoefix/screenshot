//! Has pictures translated, by a program that is there for one translation only.

use std::io::{self, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Sender};
use std::{env, thread};

use screenshot_reading::Picture;

use crate::{Answer, LetterJob, ModelAccess, Request, TranslateJob, hear, send};

const NAME: &str = if cfg!(windows) { "screenshot-reader.exe" } else { "screenshot-reader" };
/// What makes it translate instead of only read.
pub const ARGUMENT: &str = "--translate";

/// What the program says, with the pixels behind it. None when it has ended.
pub type Said = Option<(Answer, Vec<u8>)>;

/// The running program. It keeps the models that read and everything that it knows about a picture, and it is on the network while
/// somebody is asked. It ends with this, at once and whatever it is doing, and that gives all of its memory back.
#[derive(Debug)]
pub struct Translator {
    child: Child,
    requests: Sender<(Request, Option<Arc<Picture>>)>,
    last: AtomicU32,
}

impl Translator {
    /// Starts the one next to this program. `tell` gets everything that it says, on another thread.
    pub fn start(tell: impl Fn(Said) + Send + 'static) -> io::Result<Self> {
        Self::start_at(env::current_exe()?.with_file_name(NAME), tell)
    }

    /// The same for one that is somewhere else.
    pub fn start_at(path: PathBuf, tell: impl Fn(Said) + Send + 'static) -> io::Result<Self> {
        let mut command = Command::new(path);
        command.arg(ARGUMENT).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            /// No console appears.
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            command.creation_flags(CREATE_NO_WINDOW);
        }
        let mut child = command.spawn()?;
        let (input, output) = child.stdin.take().zip(child.stdout.take()).ok_or(io::ErrorKind::BrokenPipe)?;
        let (requests, waiting) = mpsc::channel();
        // Both on threads of their own: a program that hangs must not keep anybody waiting. They end when the program does.
        thread::spawn(move || write(input, waiting));
        thread::spawn(move || {
            let mut output = BufReader::new(output);
            // There is no use in listening to somebody who makes no sense.
            while let Ok(Some(said)) = hear(&mut output) {
                tell(Some(said));
            }
            tell(None);
        });
        Ok(Self { child, requests, last: AtomicU32::new(0) })
    }

    /// Returns the number that all answers to this have.
    pub fn translate(&self, picture: Arc<Picture>, job: TranslateJob) -> u32 {
        let (width, height) = (picture.width(), picture.height());
        self.ask(Some(picture), |id| Request::Translate { id, width, height, job: job.into() })
    }

    /// Writes texts of the user in place of the original.
    pub fn letter(&self, picture: Arc<Picture>, job: LetterJob) -> u32 {
        let (width, height) = (picture.width(), picture.height());
        self.ask(Some(picture), |id| Request::Letter { id, width, height, job: job.into() })
    }

    /// Tries to reach a service.
    pub fn check(&self, access: ModelAccess) -> u32 {
        self.ask(None, |id| Request::Check { id, access: access.into() })
    }

    /// Passes on what the assistant of a translation has said, and None when it has ended.
    pub fn pass_on(&self, id: u32, line: Option<String>) {
        self.say(Request::Heard { id, line }, None);
    }

    /// Nobody waits for this one any more.
    pub fn stop(&self, id: u32) {
        self.say(Request::Stop { id }, None);
    }

    fn ask(&self, picture: Option<Arc<Picture>>, request: impl FnOnce(u32) -> Request) -> u32 {
        let id = self.last.fetch_add(1, Ordering::Relaxed).wrapping_add(1);
        self.say(request(id), picture);
        id
    }

    fn say(&self, request: Request, picture: Option<Arc<Picture>>) {
        // It has ended if nobody takes this, and that is told in another way.
        let _ = self.requests.send((request, picture));
    }
}

impl Drop for Translator {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn write(mut input: impl Write, requests: mpsc::Receiver<(Request, Option<Arc<Picture>>)>) {
    for (mut request, picture) in requests {
        let sent = send(&mut input, &request, picture.as_ref().map_or(&[], |picture| picture.pixels()));
        request.forget_key();
        if sent.is_err() {
            break;
        }
    }
}
