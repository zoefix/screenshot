//! The side of the app.

use std::fs;
use std::io::{self, BufReader, ErrorKind, PipeReader, PipeWriter};
use std::path::{Path, PathBuf};
use std::process::Child;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::Duration;

use screenshot_settings::read_message;
use serde::Serialize;

use super::{Frames, Progress, ROLL, Reply, Turn};
use crate::encoder::Program;
use crate::encoder::message::{Job, receive_part, send};
use crate::encoder::program::start;
use crate::finishing::long::{BITMAP, IMAGE, ORIGINAL};
use crate::{Failure, Style, Thumbnail, files, limits};

/// Nobody has to wait longer than this for a program that still works: for a picture, and for the finished image.
const PATIENCE: Duration = Duration::from_secs(20);
const LAST_PATIENCE: Duration = Duration::from_secs(300);

/// One that grows in the process of the encoder. Whoever asks for something waits for the answer, so this belongs on a
/// thread of its own. Nothing is left of it when it is dropped, unless it was finished.
#[derive(Debug)]
pub struct LongImage {
    frames: Frames,
    folder: PathBuf,
    input: PipeWriter,
    output: BufReader<PipeReader>,
    guard: Guard,
}

/// Where everything is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LongFinished {
    /// The finished image as a PNG, and how many pixels it has.
    pub image: PathBuf,
    pub size: (u32, u32),
    /// The pixels as they were on the screen, as a PNG.
    pub original: PathBuf,
    pub original_size: (u32, u32),
    /// A device independent bitmap for the clipboard. Very long images have none.
    pub bitmap: Option<PathBuf>,
    /// For a card that stands for the image.
    pub card: Thumbnail,
    /// The beginning of the finished image in small, as a PNG, for the history.
    pub preview: Vec<u8>,
}

fn failed(error: io::Error) -> Failure {
    Failure { text: "error.scroll", detail: error.to_string() }
}

fn strange() -> io::Error {
    io::Error::new(ErrorKind::InvalidData, "the encoder has answered another question")
}

impl LongImage {
    pub fn begin(program: &Program, frames: Frames, folder: &Path) -> Result<Self, Failure> {
        let begun = || -> io::Result<Self> {
            let mut command = program.command()?;
            command.current_dir(folder);
            let (child, input, output) = start(command)?;
            let (folder, output, guard) = (folder.to_owned(), BufReader::new(output), Guard::new(child));
            let mut long = Self { frames, folder, input, output, guard };
            long.ask(PATIENCE, &Job::Long { frames }, &[], |reply, _| {
                if reply == Reply::Ready { Ok(()) } else { Err(strange()) }
            })?;
            Ok(long)
        };
        begun().map_err(failed)
    }

    /// Hands over the next picture: BGRA without gaps, as large as all others. If the image has grown, all of it comes
    /// back in small, with no more pixels than `preview` has room for.
    pub fn add(&mut self, pixels: &[u8], preview: (u32, u32)) -> Result<(Progress, Option<Thumbnail>), Failure> {
        // The encoder would take the next message for pixels.
        if limits::length(self.frames.width, self.frames.height) != Some(pixels.len()) {
            return Err(failed(io::Error::new(ErrorKind::InvalidInput, "a picture of another size")));
        }
        let added = self.ask(PATIENCE, &Turn::Add { preview }, &[pixels], |reply, output| match reply {
            Reply::Added { progress, preview: size } => {
                let small = size.map(|size| receive_small(output, size, preview)).transpose()?;
                Ok((progress, small))
            }
            _ => Err(strange()),
        });
        added.map_err(failed)
    }

    /// Nothing has changed for a while since the last picture. Some programs show a page that has moved on before all of
    /// it is painted, so the end of the image becomes what it looks like now. If it has another one then, this returns the
    /// same as for a new picture.
    pub fn settle(&mut self, preview: (u32, u32)) -> Result<Option<(Progress, Option<Thumbnail>)>, Failure> {
        let settled = self.ask(PATIENCE, &Turn::Settle { preview }, &[], |reply, output| match reply {
            Reply::Settled { progress, preview: size } => {
                let small = size.map(|size| receive_small(output, size, preview)).transpose()?;
                Ok(progress.map(|progress| (progress, small)))
            }
            _ => Err(strange()),
        });
        settled.map_err(failed)
    }

    /// Makes the files. There are at most so many pixels in a small picture, across and down.
    pub fn finish(mut self, style: &Style, card: (u32, u32), preview: (u32, u32)) -> Result<LongFinished, Failure> {
        // If it is gone, there is a color that takes its place.
        let picture = style.picture.as_deref().and_then(|path| files::read(path).ok()).unwrap_or_default();
        let look = Box::new(style.look.clone());
        let turn = Turn::Finish { look, is_reduced: style.is_reduced, picture: picture.len() as u64, card, preview };
        let folder = self.folder.clone();
        let finished = self.ask(LAST_PATIENCE, &turn, &[&picture], |reply, output| match reply {
            Reply::Finished { size, original, has_bitmap, card: small, preview } => Ok(LongFinished {
                image: folder.join(IMAGE),
                size,
                original: folder.join(ORIGINAL),
                original_size: original,
                bitmap: has_bitmap.then(|| folder.join(BITMAP)),
                card: receive_small(output, small, card)?,
                preview: receive_part(output, preview)?,
            }),
            _ => Err(strange()),
        });
        let is_right = |finished: &LongFinished| {
            let files = [Some(&finished.image), Some(&finished.original), finished.bitmap.as_ref()];
            let has_size = |(width, height): (u32, u32)| limits::is_image(width, height);
            let are_there = files.iter().flatten().all(|file| file.is_file());
            are_there && has_size(finished.size) && has_size(finished.original_size)
        };
        finished.and_then(|finished| if is_right(&finished) { Ok(finished) } else { Err(strange()) }).map_err(failed)
    }

    /// Says something and lets `take` read what belongs to the answer.
    fn ask<T>(
        &mut self,
        patience: Duration,
        message: &impl Serialize,
        parts: &[&[u8]],
        take: impl FnOnce(Reply, &mut BufReader<PipeReader>) -> io::Result<T>,
    ) -> io::Result<T> {
        let Self { input, output, guard, .. } = self;
        let result = guard.within(patience, || -> io::Result<T> {
            send(input, message, parts)?;
            match read_message::<Reply>(output)?.ok_or(ErrorKind::UnexpectedEof)? {
                Reply::Failed { problem } => Err(io::Error::other(problem)),
                reply => take(reply, output),
            }
        });
        if guard.is_late.load(Ordering::Relaxed) {
            return Err(io::Error::new(ErrorKind::TimedOut, "the encoder has taken too long"));
        }
        result
    }
}

impl Drop for LongImage {
    fn drop(&mut self) {
        self.guard.end();
        // The program does this itself, unless it was stopped in the middle of something.
        let _ = fs::remove_file(self.folder.join(ROLL));
    }
}

/// The pixels of a small picture that fits into the room for it.
fn receive_small(output: &mut BufReader<PipeReader>, size: (u32, u32), room: (u32, u32)) -> io::Result<Thumbnail> {
    let (width, height) = size;
    let length = limits::length(width, height).filter(|_| width <= room.0.max(1) && height <= room.1.max(1));
    Ok(Thumbnail { pixels: receive_part(output, length.ok_or_else(strange)? as u64)?, width, height })
}

/// Ends the program when it takes too long for something, and when nobody needs it any more.
#[derive(Debug)]
struct Guard {
    child: Arc<Mutex<Child>>,
    /// How long the next answer may take, or nothing while nobody waits.
    orders: Sender<Option<Duration>>,
    is_late: Arc<AtomicBool>,
}

fn lock(child: &Mutex<Child>) -> MutexGuard<'_, Child> {
    child.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Guard {
    fn new(child: Child) -> Self {
        let (child, is_late) = (Arc::new(Mutex::new(child)), Arc::new(AtomicBool::new(false)));
        let (orders, received) = mpsc::channel();
        let (theirs, late) = (Arc::clone(&child), Arc::clone(&is_late));
        thread::spawn(move || watch(&received, &theirs, &late));
        Self { child, orders, is_late }
    }

    fn within<T>(&self, patience: Duration, work: impl FnOnce() -> T) -> T {
        let _ = self.orders.send(Some(patience));
        let result = work();
        let _ = self.orders.send(None);
        result
    }

    fn end(&self) {
        let mut child = lock(&self.child);
        let _ = child.kill();
        let _ = child.wait();
    }
}

fn watch(orders: &Receiver<Option<Duration>>, child: &Mutex<Child>, is_late: &AtomicBool) {
    let mut patience = None;
    loop {
        let order = match patience {
            Some(time) => orders.recv_timeout(time),
            None => orders.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        match order {
            Ok(next) => patience = next,
            Err(RecvTimeoutError::Timeout) => {
                is_late.store(true, Ordering::Relaxed);
                let _ = lock(child).kill();
                patience = None;
            }
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
}
