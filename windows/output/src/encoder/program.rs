//! Has something done by `screenshot-encoder.exe`.

use std::io::{self, BufReader, ErrorKind, PipeReader, PipeWriter};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;
use std::{env, thread};

use screenshot_settings::ImageFormat;

use super::long::{Frames, LongImage};
use super::message::{Job, Reply, receive_reply, send};
use crate::{Failure, FileOrder, Finished, Foreign, Order, Shot, Surroundings, backdrops, finishing, opening};

const NAME: &str = if cfg!(windows) { "screenshot-encoder.exe" } else { "screenshot-encoder" };
const STUDIO: &str = "Studio";

/// Nobody has to wait longer than this for something that still works.
const PATIENCE: Duration = Duration::from_secs(30);
/// Some encoders need seconds for a large image. That is two for every million pixels.
const BYTES_PER_SECOND: u64 = 2_000_000;

/// Whoever does what needs libraries of the system.
pub trait Encoder {
    fn ask(&self, job: &Job, parts: &[&[u8]]) -> io::Result<Reply>;
}

/// The program next to this one. It does a single job and ends, which gives all of its memory back.
#[derive(Debug, Clone, Default)]
pub struct Program {
    path: Option<PathBuf>,
}

impl Program {
    /// One that is somewhere else, for tests.
    pub fn at(path: &Path) -> Self {
        Self { path: Some(path.to_owned()) }
    }

    pub fn finish(&self, shot: Shot, order: &Order) -> Result<Finished, Failure> {
        finishing::finish(self, shot, order)
    }

    pub fn add_backdrop(&self, file: &Path, surroundings: &Surroundings) -> Result<String, Failure> {
        backdrops::add(self, file, surroundings)
    }

    pub fn available_formats(&self) -> Result<Vec<ImageFormat>, Failure> {
        finishing::formats(self)
    }

    pub fn open_picture(&self, picture: Foreign) -> Result<Shot, Failure> {
        opening::open(self, picture)
    }

    pub fn convert(&self, file: &Path, order: &FileOrder) -> Result<PathBuf, Failure> {
        finishing::convert(self, file, order)
    }

    pub fn begin_long_image(&self, frames: Frames, folder: &Path) -> Result<LongImage, Failure> {
        LongImage::begin(self, frames, folder)
    }

    pub(super) fn command(&self) -> io::Result<Command> {
        let path = match &self.path {
            Some(path) => path.clone(),
            None => beside(&env::current_exe()?),
        };
        Ok(Command::new(path))
    }
}

/// The program is next to the one that stays open. The windows that close are in a folder of their own below that.
fn beside(program: &Path) -> PathBuf {
    let folder = program.parent().unwrap_or(program);
    let is_below = folder.file_name().is_some_and(|name| name == STUDIO);
    folder.parent().filter(|_| is_below).unwrap_or(folder).join(NAME)
}

impl Encoder for Program {
    fn ask(&self, job: &Job, parts: &[&[u8]]) -> io::Result<Reply> {
        let bytes: u64 = parts.iter().map(|part| part.len() as u64).sum();
        converse(self.command()?, job, parts, PATIENCE + Duration::from_secs(bytes / BYTES_PER_SECOND))
    }
}

/// Starts the program. What it hears and what it says goes over pipes that have no names.
pub(super) fn start(mut command: Command) -> io::Result<(Child, PipeWriter, PipeReader)> {
    let (their_input, input) = io::pipe()?;
    let (output, their_output) = io::pipe()?;
    command.stdin(their_input).stdout(their_output).stderr(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(windows::Win32::System::Threading::CREATE_NO_WINDOW.0);
    }
    // The command holds the other ends of the pipes, and as long as anybody does, nobody notices that the program has
    // ended. So it must not outlive this.
    Ok((command.spawn()?, input, output))
}

/// Lets the program do a job and waits for the answer.
fn converse(command: Command, job: &Job, parts: &[&[u8]], patience: Duration) -> io::Result<Reply> {
    let (child, mut input, output) = start(command)?;
    let child = Mutex::new(child);
    let is_late = AtomicBool::new(false);
    let (done, is_done) = mpsc::channel::<()>();
    let (child, is_late) = (&child, &is_late);
    let lock = || child.lock().unwrap_or_else(PoisonError::into_inner);
    thread::scope(|scope| {
        // Whoever writes everything before reading anything may wait for a program that does the same.
        scope.spawn(move || {
            // If the program does not want to hear all of it, its answer says why.
            let _ = send(&mut input, job, parts);
        });
        scope.spawn(move || {
            if is_done.recv_timeout(patience) == Err(RecvTimeoutError::Timeout) {
                is_late.store(true, Ordering::Relaxed);
                let _ = lock().kill();
            }
        });
        let reply = receive_reply(&mut BufReader::new(output));
        // There is nothing left to do for it, whatever it thinks. This also ends the first of the threads.
        let mut child = lock();
        let _ = child.kill();
        let status = child.wait();
        drop(child);
        drop(done);
        reply.map_err(|error| {
            if is_late.load(Ordering::Relaxed) {
                return io::Error::new(ErrorKind::TimedOut, "the encoder has taken too long");
            }
            let status = status.map_or_else(|error| error.to_string(), |status| status.to_string());
            io::Error::new(error.kind(), format!("the encoder has ended without an answer: {error}, {status}"))
        })
    })
}

/// With small programs that every system but Windows has. The real one is tested where it is made.
#[cfg(all(test, unix))]
mod tests {
    use std::time::Instant;

    use super::*;
    use crate::encoder::Answer;

    #[test]
    fn finds_the_program_from_both_folders() {
        let app = Path::new("Programs").join("Screenshot");
        let expected = app.join(NAME);
        assert_eq!(beside(&app.join("Screenshot.exe")), expected);
        assert_eq!(beside(&app.join(STUDIO).join("Screenshot Studio.exe")), expected);
    }

    fn shell(script: &str) -> Command {
        let mut command = Command::new("/bin/sh");
        command.args(["-c", script]);
        command
    }

    const LONG: Duration = Duration::from_secs(60);

    #[test]
    fn takes_an_answer_that_comes_before_all_was_said() {
        // More than any pipe holds, and nobody reads it.
        let pixels = vec![7; 4 << 20];
        let command = shell(r#"echo '{"type":"backdrop","file":3}'; printf abc; exec sleep 60"#);
        let (answer, parts) = converse(command, &Job::Formats, &[&pixels], LONG).unwrap();
        assert_eq!((answer, parts), (Answer::Backdrop { file: 3 }, vec![b"abc".to_vec()]));
    }

    #[test]
    fn a_program_that_ends_without_an_answer_is_an_error() {
        for script in
            ["exit 3", "cat > /dev/null", "echo nonsense", r#"echo '{"type":"backdrop","file":9}'; printf abc"#]
        {
            let error = converse(shell(script), &Job::Formats, &[&[0; 100]], LONG).unwrap_err();
            assert!(error.to_string().contains("without an answer"), "{script}: {error}");
        }
        let missing = Program::at(Path::new("/nowhere/screenshot-encoder"));
        assert_eq!(missing.ask(&Job::Formats, &[]).unwrap_err().kind(), ErrorKind::NotFound);
    }

    #[test]
    fn nobody_waits_forever() {
        let start = Instant::now();
        let error = converse(shell("exec sleep 60"), &Job::Formats, &[], Duration::from_millis(200)).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::TimedOut);
        assert!(start.elapsed() < Duration::from_secs(30));
    }
}
