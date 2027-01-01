//! What needs Media Foundation and the graphics card.

mod animation;
mod copying;
mod encoding;
mod estimating;
mod opening;
mod pictures;
mod shelf;
mod sounds;
mod stage;
mod stream;
mod task;
mod voice;

use std::fs::{self, File};
use std::io::{BufWriter, Write};
use std::path::Path;

use screenshot_media::{Failure, Graphics, System, has_card, is_available};
use screenshot_recording::{MovieAbout, Problem};
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::core::HSTRING;

use self::task::{Reel, Task, Unfinished};
use crate::service::{Made, Maker, Order, Wish};
use crate::span::seconds;
use crate::strip::{self, Strip};
use crate::trouble::Trouble;

/// With less than that on the disk it is clear why a file could not be written.
const ROOM: u64 = 32 << 20;

/// Opens movies and makes other files of them, one at a time. What takes a moment to get ready stays for the next one.
#[derive(Default)]
pub struct Workshop {
    // In this order, because the second one has to be there as long as the first one is.
    graphics: Option<Graphics>,
    system: Option<System>,
}

impl From<Failure> for Trouble {
    fn from(failure: Failure) -> Self {
        Self::new(failure)
    }
}

impl Workshop {
    fn prepare(&mut self) -> Result<(), Trouble> {
        if self.system.is_none() {
            if !is_available() {
                return Err(Trouble::Other(Problem::NoMedia));
            }
            self.system = Some(System::start()?);
        }
        Ok(())
    }

    fn graphics(&mut self) -> Result<Graphics, Trouble> {
        self.prepare()?;
        let graphics = match self.graphics.take() {
            Some(graphics) => graphics,
            None => Graphics::new(None)?,
        };
        Ok(self.graphics.insert(graphics).clone())
    }

    /// The graphics card may be gone, because its driver was replaced or because the computer has slept. So whatever
    /// went wrong, the next time begins with a new one.
    fn checked<T>(&mut self, result: Result<T, Trouble>) -> Result<T, Trouble> {
        if matches!(result, Err(Trouble::Other(_))) {
            self.graphics = None;
        }
        result
    }

    fn make(
        &mut self,
        order: &Order<'_>,
        target: &Path,
        wish: &Wish<'_>,
        tell: &mut dyn FnMut(f64),
    ) -> Result<Made, Trouble> {
        let reel = Reel::open(order.source, || self.prepare())?;
        let task = Task::new(order, &reel)?;
        self.prepare()?;
        let format = order.job.format;
        if format.is_sound() {
            return voice::write(&task, target, wish, tell);
        }
        if format.is_animation() {
            let mut out = BufWriter::new(File::create_new(target)?);
            animation::animate(&task, false, &self.graphics()?, wish, tell, |bytes| out.write_all(bytes).is_ok())?;
            out.flush()?;
            drop(out);
            let length = seconds(task.span.length());
            return Ok(Made { bytes: fs::metadata(target)?.len(), size: animation::size(&task), seconds: length });
        }
        if let Some(made) = copying::copy(&task, target, wish, tell)? {
            return Ok(made);
        }
        encoding::encode(&task, target, &self.graphics()?, wish, tell)
    }
}

impl Maker for Workshop {
    fn open(&mut self, source: &Path, strip: strip::Size, wish: &Wish<'_>) -> Result<(MovieAbout, Strip), Trouble> {
        let reel = Reel::open(source, || self.prepare())?;
        let about = MovieAbout { has_card: has_card(), ..reel.footage.about() };
        let Some(size) = strip::size(strip, reel.footage.size)? else { return Ok((about, Strip::default())) };
        let strip = self.graphics().and_then(|graphics| opening::strip(source, &reel.footage, size, &graphics, wish));
        match self.checked(strip) {
            Ok(strip) => Ok((about, strip)),
            Err(Trouble::Unwanted) => Err(Trouble::Unwanted),
            // Nothing here can decode it, but its sounds and the file as it is can still be used.
            Err(_) => Ok((about, Strip::default())),
        }
    }

    fn export(
        &mut self,
        order: &Order<'_>,
        target: &Path,
        wish: &Wish<'_>,
        tell: &mut dyn FnMut(f64),
    ) -> Result<Made, Trouble> {
        let file = Unfinished::new(target.to_owned())?;
        let made = self.make(order, target, wish, tell);
        match self.checked(made) {
            Ok(made) => {
                file.finish();
                Ok(made)
            }
            Err(Trouble::Other(_)) if is_full(target) => Err(Trouble::Other(Problem::DiskFull)),
            Err(trouble) => Err(trouble),
        }
    }

    fn estimate(&mut self, order: &Order<'_>, wish: &Wish<'_>) -> Result<u64, Trouble> {
        let reel = Reel::open(order.source, || self.prepare())?;
        let task = Task::new(order, &reel)?;
        let found = estimating::estimate(&task, || self.graphics(), wish);
        self.checked(found)
    }
}

/// Whether there is no room left where a file was going to be.
fn is_full(target: &Path) -> bool {
    let Some(folder) = target.parent() else { return false };
    let mut free = 0;
    // SAFETY: The path and the place for the number are valid during the call.
    let asked = unsafe { GetDiskFreeSpaceExW(&HSTRING::from(folder), Some(&mut free), None, None) };
    asked.is_ok() && free < ROOM
}
