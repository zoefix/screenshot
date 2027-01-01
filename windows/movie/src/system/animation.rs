//! Turns what is left of a movie into a GIF, a WebP or an APNG, picture by picture.

use screenshot_codec::{Animation, AnimationFormat};
use screenshot_image::Image;
use screenshot_media::Graphics;
use screenshot_recording::MovieFormat;

use super::pictures::Pictures;
use super::shelf::Picture;
use super::stage::Copier;
use super::task::{Drawing, Task};
use crate::pace::Beats;
use crate::service::Wish;
use crate::shape::{scaled, share};
use crate::span::Cut;
use crate::surround::let_through;
use crate::trouble::Trouble;

/// Pictures in each second.
const USUAL_RATE: u32 = 15;
const HIGHEST_RATE: u32 = 50;

pub fn size(task: &Task<'_>) -> (u32, u32) {
    scaled(task.full, share(task.full, task.order.job.width))
}

/// Hands the bytes of the file to `write`, which returns false when they cannot be kept. With `is_single` there is only
/// the first picture.
pub fn animate(
    task: &Task<'_>,
    is_single: bool,
    graphics: &Graphics,
    wish: &Wish<'_>,
    tell: &mut dyn FnMut(f64),
    write: impl FnMut(&[u8]) -> bool,
) -> Result<(), Trouble> {
    let (job, length, size) = (task.order.job, task.span.length(), size(task));
    let quality = if job.quality.is_finite() { job.quality.clamp(0.0, 1.0) } else { 0.8 };
    let format = match job.format {
        MovieFormat::Webp => AnimationFormat::Webp,
        MovieFormat::Apng => AnimationFormat::Apng,
        _ => AnimationFormat::Gif,
    };
    let animation = Animation::new(format, size.0 as usize, size.1 as usize, quality, write).map_err(Trouble::new)?;
    let drawing = task.stage(graphics, size, !job.format.has_transparency())?;
    let mut film = Film { drawing, copier: Copier::new(graphics, size)?, size, pixels: Vec::new(), animation };

    let mut pictures = Pictures::open(task.order.source, task.part, graphics)?;
    if task.span.start > 0 {
        pictures.seek(task.span.start)?;
    }
    let mut cut = Cut::new(task.span);
    let mut beats = Beats::new(job.rate.unwrap_or(USUAL_RATE).min(HIGHEST_RATE));
    let mut waiting: Option<Picture> = None;
    while let Some((picture, time)) = cut.next(|| pictures.next())? {
        wish.check()?;
        let shown = beats.next(time);
        // How long a picture is to be seen is known when the next one comes.
        if let Some((before, length)) = waiting.replace(picture).zip(shown) {
            film.add(&before, length)?;
            if is_single {
                return film.finish();
            }
        }
        tell(time as f64 / length as f64);
    }
    let last = waiting.ok_or_else(|| Trouble::new("there are no pictures in the movie"))?;
    film.add(&last, beats.last(length))?;
    film.finish()
}

/// An animation that is being made.
struct Film<W> {
    drawing: Drawing,
    copier: Copier,
    size: (u32, u32),
    pixels: Vec<u8>,
    animation: Animation<W>,
}

impl<W: FnMut(&[u8]) -> bool> Film<W> {
    fn add(&mut self, picture: &Picture, milliseconds: u32) -> Result<(), Trouble> {
        let drawn = match &self.drawing.stage {
            Some(stage) => stage.draw(&picture.texture)?,
            None => &picture.texture,
        };
        self.copier.read(drawn, &mut self.pixels)?;
        match &self.drawing.opacity {
            Some(opacity) => let_through(&mut self.pixels, opacity),
            // Whatever a decoder says about it, nobody can see through a movie.
            None => self.pixels.as_chunks_mut::<4>().0.iter_mut().for_each(|pixel| pixel[3] = u8::MAX),
        }
        let (width, height) = (self.size.0 as usize, self.size.1 as usize);
        let image = Image::new(&self.pixels, width, height, width * 4)?;
        self.animation.add(&image, milliseconds).map_err(Trouble::new)
    }

    fn finish(mut self) -> Result<(), Trouble> {
        self.animation.finish().map_err(Trouble::new)
    }
}
