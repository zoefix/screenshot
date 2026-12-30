//! Animations: pictures that follow each other become a GIF, a WebP or an APNG.
//!
//! All three work alike. Only the smallest area around what has changed since the last frame is written, and what has
//! not changed in it is left out. How long a frame is to be seen is known when the next one comes, so the last one
//! waits.

mod apng;
mod area;
mod clock;
mod colors;
mod gif;
mod queue;
mod spool;
#[cfg(test)]
mod tests;
mod webp;

use std::{fmt, mem};

use screenshot_image::Image;

use self::apng::ApngEncoder;
use self::gif::GifEncoder;
use self::webp::WebpEncoder;
use crate::EncodeError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnimationFormat {
    Gif,
    Webp,
    Apng,
}

impl AnimationFormat {
    /// What the format allows, except for APNG, which would allow more than any screen can show.
    fn longest_side(self) -> usize {
        match self {
            Self::Gif => 65_535,
            Self::Webp => 16_383,
            Self::Apng => 16_384,
        }
    }
}

/// Takes the next bytes of a file. Returns false when they cannot be kept.
type Write<'a> = dyn FnMut(&[u8]) -> bool + 'a;

/// Makes the file of one format.
trait Encoder {
    /// Adds a picture of the right size that is to stay for some milliseconds.
    fn add(&mut self, picture: &Image<'_>, milliseconds: u32, write: &mut Write<'_>) -> Result<(), EncodeError>;

    /// Writes what is left. Fails when there is no picture.
    fn finish(&mut self, write: &mut Write<'_>) -> Result<(), EncodeError>;
}

/// An animation that repeats forever. Its file is handed over piece by piece, always on the thread of the caller.
pub struct Animation<W> {
    format: AnimationFormat,
    width: usize,
    height: usize,
    state: State,
    write: W,
}

enum State {
    Open(Box<dyn Encoder>),
    Finished,
    Failed,
}

impl<W: FnMut(&[u8]) -> bool> Animation<W> {
    /// `quality` goes from 0 to 1. It says how large the differences are that a GIF or a WebP may have, and with them
    /// the colors and the dithering of the one and the compression of the other. An APNG never has any. `write` takes
    /// the next bytes of the file, and returns false when they cannot be kept, which ends the animation.
    pub fn new(
        format: AnimationFormat,
        width: usize,
        height: usize,
        quality: f64,
        write: W,
    ) -> Result<Self, EncodeError> {
        let sides = 1..=format.longest_side();
        if !sides.contains(&width) || !sides.contains(&height) || !(0.0..=1.0).contains(&quality) {
            return Err(EncodeError::InvalidArgument);
        }
        let encoder: Box<dyn Encoder> = match format {
            AnimationFormat::Gif => Box::new(GifEncoder::new(width, height, quality)?),
            AnimationFormat::Webp => Box::new(WebpEncoder::new(width, height, quality)?),
            AnimationFormat::Apng => Box::new(ApngEncoder::new(width, height)?),
        };
        Ok(Self { format, width, height, state: State::Open(encoder), write })
    }

    /// Adds a picture in sRGB that is to stay for some milliseconds.
    pub fn add(&mut self, picture: &Image<'_>, milliseconds: u32) -> Result<(), EncodeError> {
        if (picture.width(), picture.height()) != (self.width, self.height) {
            return Err(EncodeError::InvalidArgument);
        }
        let mut encoder = self.encoder()?;
        encoder.add(picture, milliseconds, &mut self.write)?;
        self.state = State::Open(encoder);
        Ok(())
    }

    /// Writes what is left. Fails when there is no picture. Nothing can be added afterwards.
    pub fn finish(&mut self) -> Result<(), EncodeError> {
        let mut encoder = self.encoder()?;
        encoder.finish(&mut self.write)?;
        self.state = State::Finished;
        Ok(())
    }

    /// The encoder, to be put back when it has done its work. If it fails, or even panics, the animation has failed.
    fn encoder(&mut self) -> Result<Box<dyn Encoder>, EncodeError> {
        match mem::replace(&mut self.state, State::Failed) {
            State::Open(encoder) => Ok(encoder),
            State::Finished => {
                self.state = State::Finished;
                Err(EncodeError::InvalidArgument)
            }
            State::Failed => Err(EncodeError::Failed),
        }
    }
}

impl<W> fmt::Debug for Animation<W> {
    /// Without the pictures: what is on the screen does not belong in a log.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Animation({:?}, {} × {})", self.format, self.width, self.height)
    }
}

fn hand_over(bytes: &[u8], write: &mut Write<'_>) -> Result<(), EncodeError> {
    if write(bytes) { Ok(()) } else { Err(EncodeError::Failed) }
}
