//! Writes what is to be heard of a movie into a file of its own.

use std::fs::{self, File};
use std::io::{BufWriter, Seek, Write};
use std::path::Path;

use screenshot_media::SoundWriter;
use screenshot_recording::MovieFormat;

use super::sounds::{Ear, mix};
use super::task::Task;
use crate::service::{Made, Wish};
use crate::sound::{BIT_RATE, Mix, moments, wav};
use crate::span::seconds;
use crate::trouble::Trouble;

/// Compressed. `tell` hears the time up to which everything is done.
pub fn speak(mix: &mut Mix<Ear>, file: &Path, wish: &Wish<'_>, tell: &mut dyn FnMut(i64)) -> Result<(), Trouble> {
    let mut writer = SoundWriter::create(file, BIT_RATE)?;
    while let Some((time, sound)) = mix.next()? {
        wish.check()?;
        writer.add(&sound)?;
        tell(time);
    }
    writer.finish()?;
    Ok(())
}

/// About how many bytes the file is going to have.
pub fn estimate(task: &Task<'_>) -> Result<u64, Trouble> {
    let length = task.span.length();
    if task.order.job.format == MovieFormat::Wav {
        return plain_length(length).map(u64::from);
    }
    // A hundredth is for the index.
    Ok((seconds(length) * f64::from(BIT_RATE) / 8.0 * 1.01) as u64)
}

pub fn write(task: &Task<'_>, target: &Path, wish: &Wish<'_>, tell: &mut dyn FnMut(f64)) -> Result<Made, Trouble> {
    let length = task.span.length();
    let mix = mix(task.order.source, &task.order.job.volumes, task.footage().sounds, &task.span)?;
    let mut mix = mix.ok_or_else(|| Trouble::new("there is nothing to hear"))?;
    let mut tell = |time: i64| tell(time as f64 / length as f64);
    if task.order.job.format == MovieFormat::Wav {
        plain_length(length)?;
        write_plain(&mut mix, target, wish, &mut tell)?;
    } else {
        speak(&mut mix, target, wish, &mut tell)?;
    }
    Ok(Made { bytes: fs::metadata(target)?.len(), size: (0, 0), seconds: seconds(length) })
}

/// Fails before anything is written when there is too much of it.
fn plain_length(length: i64) -> Result<u32, Trouble> {
    wav::length(moments(length).unsigned_abs()).ok_or_else(|| Trouble::new("such a file cannot hold so much sound"))
}

fn write_plain(mix: &mut Mix<Ear>, target: &Path, wish: &Wish<'_>, tell: &mut dyn FnMut(i64)) -> Result<(), Trouble> {
    let mut out = BufWriter::new(File::create_new(target)?);
    out.write_all(&[0; wav::HEADER])?;
    let (mut count, mut bytes) = (0, Vec::new());
    while let Some((time, sound)) = mix.next()? {
        wish.check()?;
        bytes.clear();
        wav::write(&sound, &mut bytes);
        out.write_all(&bytes)?;
        count += sound.len() as u64;
        tell(time);
    }
    let header = wav::header(count).ok_or_else(|| Trouble::new("such a file cannot hold so much sound"))?;
    out.rewind()?;
    out.write_all(&header)?;
    out.flush()?;
    Ok(())
}
