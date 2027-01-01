//! Writes movies whose pictures are decoded, drawn and encoded once more.

use std::fs;
use std::path::Path;

use screenshot_media::{Graphics, MovieWriter, Plan, can_write};
use screenshot_recording::Problem;

use super::pictures::Pictures;
use super::sounds::{Ear, mix};
use super::task::Task;
use crate::pace::Pace;
use crate::plan::PicturePlan;
use crate::service::{Made, Wish};
use crate::sound::{Mix, time};
use crate::span::{Cut, SECOND, seconds};
use crate::trouble::Trouble;

/// So often a movie is written anew when it has become too large.
const ATTEMPTS: u32 = 4;

/// Sounds are written a little before the pictures of the same time, so that nobody has to wait for them.
const LEAD: i64 = SECOND / 5;

pub fn plan(task: &Task<'_>) -> Result<PicturePlan, Trouble> {
    let has_sound = !task.sounds().is_empty();
    PicturePlan::new(task.footage(), task.order.job, task.full, seconds(task.span.length()), has_sound)
}

/// Nothing is at `target` yet, and something may be there afterwards also when this fails.
pub fn encode(
    task: &Task<'_>,
    target: &Path,
    graphics: &Graphics,
    wish: &Wish<'_>,
    tell: &mut dyn FnMut(f64),
) -> Result<Made, Trouble> {
    let mut plan = plan(task)?;
    let most = task.order.job.largest_size.unwrap_or(u64::MAX);
    let mut smallest = u64::MAX;
    for _ in 0..ATTEMPTS {
        let made = write(task, &plan, target, graphics, wish, tell)?;
        if made.bytes <= most {
            return Ok(made);
        }
        smallest = smallest.min(made.bytes);
        plan.shrink(most as f64 / made.bytes as f64);
        fs::remove_file(target)?;
    }
    Err(Trouble::TooLarge(smallest))
}

fn write(
    task: &Task<'_>,
    plan: &PicturePlan,
    target: &Path,
    graphics: &Graphics,
    wish: &Wish<'_>,
    tell: &mut dyn FnMut(f64),
) -> Result<Made, Trouble> {
    let (source, length) = (task.order.source, task.span.length());
    let drawing = task.stage(graphics, plan.size, true)?;
    let mut voice = Voice { mix: mix(source, &task.order.job.volumes, task.footage().sounds, &task.span)?, end: 0 };
    let mut pictures = Pictures::open(source, task.part, graphics)?;
    if task.span.start > 0 {
        pictures.seek(task.span.start)?;
    }
    let mut writer = create(plan, target, graphics, voice.mix.is_some())?;
    let (mut cut, mut pace) = (Cut::new(task.span), Pace::new(plan.rate, length));
    let mut is_empty = true;
    while let Some((picture, time)) = pace.next(|| cut.next(|| pictures.next()))? {
        wish.check()?;
        voice.speak(&mut writer, time + LEAD)?;
        let drawn = match &drawing.stage {
            Some(stage) => stage.draw(&picture.texture)?,
            None => &picture.texture,
        };
        writer.add_picture(drawn, time, true)?;
        is_empty = false;
        tell(time as f64 / length as f64);
    }
    if is_empty {
        return Err(Trouble::new("there are no pictures in the movie"));
    }
    wish.check()?;
    voice.speak(&mut writer, i64::MAX)?;
    let size = writer.size();
    writer.finish(length)?;
    Ok(Made { bytes: fs::metadata(target)?.len(), size, seconds: seconds(length) })
}

fn create(plan: &PicturePlan, target: &Path, graphics: &Graphics, has_sound: bool) -> Result<MovieWriter, Trouble> {
    let wanted = Plan {
        codec: plan.codec,
        source: plan.size,
        size: plan.size,
        rate: plan.rate,
        bit_rate: Some(plan.bit_rate()),
        sounds: usize::from(has_sound),
    };
    MovieWriter::create(target, &wanted, graphics).map_err(|failure| {
        let is_possible = can_write(plan.codec, plan.size, plan.rate, graphics);
        if is_possible { failure.into() } else { Trouble::Other(Problem::NoEncoder) }
    })
}

/// The sound of a movie that is being written.
struct Voice {
    mix: Option<Mix<Ear>>,
    /// Everything before that was written.
    end: i64,
}

impl Voice {
    fn speak(&mut self, writer: &mut MovieWriter, until: i64) -> Result<(), Trouble> {
        while let Some(mix) = &mut self.mix
            && self.end < until
        {
            let Some((start, sound)) = mix.next()? else {
                self.mix = None;
                break;
            };
            writer.add_sound(0, &sound, start)?;
            self.end = start + time(sound.len() as i64);
        }
        Ok(())
    }
}
