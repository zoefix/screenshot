//! A movie together with everything that was decided about it, before anything is read.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

use screenshot_media::Graphics;
use screenshot_output::OutputLook;

use super::stage::Stage;
use super::stream::survey;
use crate::container::{self, Track};
use crate::footage::Footage;
use crate::service::Order;
use crate::shape::{Area, crop, full_size};
use crate::sound::audible;
use crate::span::Span;
use crate::surround::Layout;
use crate::trouble::Trouble;

/// A file with a movie, and what is known of it.
pub struct Reel {
    pub footage: Footage,
    /// Nothing when only the system understands the file.
    pub tracks: Option<Vec<Track>>,
}

impl Reel {
    /// `prepare` gets the system ready, which takes a moment and is not needed for most movies.
    pub fn open(source: &Path, prepare: impl FnOnce() -> Result<(), Trouble>) -> Result<Self, Trouble> {
        let about = fs::metadata(source)?;
        if !source.is_absolute() || !about.is_file() {
            return Err(Trouble::new("this is no file"));
        }
        let tracks = container::read(&mut File::open(source)?)?;
        if let Some(footage) = tracks.as_deref().and_then(|tracks| Footage::of(tracks, about.len())) {
            return Ok(Self { footage, tracks });
        }
        prepare()?;
        let found = survey(source)?;
        let footage = Footage::guessed(found.length, found.size, found.rate, found.sounds, about.len());
        if footage.length <= 0 || footage.size.0 == 0 || footage.size.1 == 0 {
            return Err(Trouble::new("there is nothing to see in the movie"));
        }
        Ok(Self { footage, tracks: None })
    }
}

#[derive(Clone, Copy)]
pub struct Task<'a> {
    pub order: Order<'a>,
    pub reel: &'a Reel,
    pub span: Span,
    /// What is left of each picture.
    pub part: Area,
    /// Nothing when the pictures stay by themselves.
    pub look: Option<&'a OutputLook>,
    /// Of the result, as long as nobody wants it smaller.
    pub full: (u32, u32),
}

impl<'a> Task<'a> {
    pub fn new(order: &Order<'a>, reel: &'a Reel) -> Result<Self, Trouble> {
        let (job, footage) = (order.job, &reel.footage);
        let part = crop(job.crop, footage.size)?;
        let look = job.look.as_deref().filter(|look| **look != OutputLook::default());
        Ok(Self {
            order: *order,
            reel,
            span: Span::new(job.start, job.end, job.speed, footage.length)?,
            part,
            look,
            full: full_size(part.size(), look, job.scale)?,
        })
    }

    pub fn footage(&self) -> &'a Footage {
        &self.reel.footage
    }

    /// The numbers of the sounds that are left, with their volumes.
    pub fn sounds(&self) -> Vec<(usize, f32)> {
        audible(self.footage().sounds, &self.order.job.volumes)
    }

    /// What draws the pictures in this size, and how opaque each pixel is where somebody can see through the result.
    /// Nothing when they can stay as they are.
    pub fn stage(&self, graphics: &Graphics, size: (u32, u32), is_opaque: bool) -> Result<Drawing, Trouble> {
        let Some(look) = self.look else {
            let is_same = self.part.size() == size;
            let stage = if is_same { None } else { Some(Stage::plain(graphics, size)?) };
            return Ok(Drawing { stage, opacity: None });
        };
        let layout = Layout::new(self.part.size(), look, self.order.job.scale, size)?;
        let surround = layout.draw(self.order.picture, is_opaque)?;
        Ok(Drawing { stage: Some(Stage::around(graphics, &surround)?), opacity: surround.opacity })
    }
}

pub struct Drawing {
    pub stage: Option<Stage>,
    pub opacity: Option<Vec<u8>>,
}

/// A file that goes away again, unless somebody says that it is finished.
#[derive(Debug)]
pub struct Unfinished {
    pub path: PathBuf,
    is_finished: bool,
}

impl Unfinished {
    /// Nobody else has a file there.
    pub fn new(path: PathBuf) -> Result<Self, Trouble> {
        if fs::symlink_metadata(&path).is_ok() {
            return Err(Trouble::from(io::Error::from(io::ErrorKind::AlreadyExists)));
        }
        Ok(Self { path, is_finished: false })
    }

    pub fn finish(mut self) {
        self.is_finished = true;
    }
}

impl Drop for Unfinished {
    fn drop(&mut self) {
        if !self.is_finished {
            // It may never have been there.
            let _ = fs::remove_file(&self.path);
        }
    }
}
