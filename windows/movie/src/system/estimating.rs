//! Finds out how large something is going to be, without making all of it.

use std::env;
use std::hash::{BuildHasher, Hasher, RandomState};

use screenshot_media::Graphics;
use screenshot_recording::MovieJob;

use super::task::{Task, Unfinished};
use super::{animation, copying, encoding, voice};
use crate::estimate::{ANIMATION, MOVIE, Sample, parts, whole};
use crate::service::{Order, Wish};
use crate::trouble::Trouble;

pub fn estimate(
    task: &Task<'_>,
    graphics: impl FnOnce() -> Result<Graphics, Trouble>,
    wish: &Wish<'_>,
) -> Result<u64, Trouble> {
    let format = task.order.job.format;
    if format.is_sound() {
        return voice::estimate(task);
    }
    if let Some(bytes) = copying::estimate(task) {
        return Ok(bytes);
    }
    let length = if format.is_animation() { ANIMATION } else { MOVIE };
    let spans = parts(&task.span, length);
    let count = |task: &Task<'_>, graphics: &Graphics, is_whole: bool| {
        if format.is_animation() { animated(task, is_whole, graphics, wish) } else { encoded(task, graphics, wish) }
    };
    if !format.is_animation() {
        // Whoever wants it smaller than possible should not have to wait for that news.
        encoding::plan(task)?;
    }
    let graphics = graphics()?;
    let Some(spans) = spans else { return Ok(count(task, &graphics, true)?.bytes) };
    // The parts have no limit of their own. The whole has, and will not be larger.
    let job = MovieJob { largest_size: None, ..task.order.job.clone() };
    let order = Order { job: &job, ..task.order };
    let samples = spans.into_iter().map(|span| count(&Task { order, span, ..*task }, &graphics, false));
    let samples = samples.collect::<Result<Vec<_>, _>>()?;
    Ok(whole(&task.span, length, &samples).min(task.order.job.largest_size.unwrap_or(u64::MAX)))
}

fn animated(task: &Task<'_>, is_whole: bool, graphics: &Graphics, wish: &Wish<'_>) -> Result<Sample, Trouble> {
    let count = |is_single: bool| {
        let mut bytes = 0;
        animation::animate(task, is_single, graphics, wish, &mut |_| {}, |piece| {
            bytes += piece.len() as u64;
            true
        })?;
        Ok::<u64, Trouble>(bytes)
    };
    let bytes = count(false)?;
    Ok(Sample { bytes, first: if is_whole { 0 } else { count(true)?.min(bytes) } })
}

fn encoded(task: &Task<'_>, graphics: &Graphics, wish: &Wish<'_>) -> Result<Sample, Trouble> {
    let name = format!("Screenshot-{:016x}.mp4", RandomState::new().build_hasher().finish());
    let file = Unfinished::new(env::temp_dir().join(name))?;
    let made = encoding::encode(task, &file.path, graphics, wish, &mut |_| {})?;
    Ok(Sample { bytes: made.bytes, first: 0 })
}
