//! Writes movies whose pictures stay as they are. Only their sounds become a single one, which is what most movies need
//! after they were recorded: hardly any player plays more than one.

use std::fs::File;
use std::io::BufWriter;
use std::path::{Path, PathBuf};

use screenshot_recording::{Codec, MovieFormat};

use super::sounds::mix;
use super::task::{Task, Unfinished};
use super::voice::speak;
use crate::container::{self, Content, Strand, Track};
use crate::service::{Made, Wish};
use crate::shape::Area;
use crate::sound::BIT_RATE;
use crate::span::seconds;
use crate::trouble::Trouble;

/// Of the time that all of it takes, for the sound. Copying the pictures takes hardly any.
const SOUND: f64 = 0.9;

/// Bytes that are written at a time.
const PIECE: usize = 1 << 20;

/// The pictures, if they can go into the result as they are. Nothing else about them may change. What is cut off at the
/// beginning would still be in the file, because the pictures after that need it, and it may be just what nobody should
/// see.
fn pictures<'a>(task: &Task<'a>) -> Option<&'a Track> {
    let (job, footage) = (task.order.job, task.footage());
    let codec = match job.format {
        MovieFormat::H264 => Codec::H264,
        MovieFormat::Hevc => Codec::Hevc,
        _ => return None,
    };
    let track = task.reel.tracks.as_ref()?.iter().find(|track| track.content == Content::Pictures)?;
    let stays = footage.codec == Some(codec)
        && task.span.start == 0
        && task.span.speed == 1.0
        && task.look.is_none()
        && task.part == Area::whole(footage.size)
        && job.largest_size.is_none()
        && job.width.is_none_or(|width| width >= footage.size.0)
        && job.rate.is_none_or(|rate| f64::from(rate) >= footage.peak);
    (stays && (task.span.end >= track.length() || track.is_in_order())).then_some(track)
}

/// A sound that can stay as it is, too: the only one, and as loud as it was.
fn own_sound<'a>(task: &Task<'a>) -> Option<&'a Track> {
    let wanted = task.sounds();
    let (index, volume) = *wanted.first()?;
    if wanted.len() > 1 || volume != 1.0 {
        return None;
    }
    let mut sounds = task.reel.tracks.as_ref()?.iter().filter(|track| track.content == Content::Sound);
    sounds.nth(index).filter(|track| track.kind() == *b"mp4a" && track.is_in_order())
}

/// Most of the time everything stays until the end.
fn cut(track: &mut Track, end: i64) {
    if end < track.length() {
        track.cut(end);
    }
}

/// About how many bytes it is going to have. Nothing when the pictures cannot stay as they are.
pub fn estimate(task: &Task<'_>) -> Option<u64> {
    let mut track = pictures(task)?.clone();
    cut(&mut track, task.span.end);
    let bytes: u64 = track.samples.iter().map(|sample| u64::from(sample.size)).sum();
    let sound = if task.sounds().is_empty() { 0.0 } else { seconds(task.span.length()) * f64::from(BIT_RATE) / 8.0 };
    // The index has about that much for each picture.
    Some(bytes + sound as u64 + track.samples.len() as u64 * 12)
}

/// Nothing when that is not possible, and then the pictures have to be encoded once more.
pub fn copy(
    task: &Task<'_>,
    target: &Path,
    wish: &Wish<'_>,
    tell: &mut dyn FnMut(f64),
) -> Result<Option<Made>, Trouble> {
    let Some(pictures) = pictures(task) else { return Ok(None) };
    let (source, length) = (task.order.source, task.span.length());
    // Goes away at the end, after everybody has closed it.
    let mut mixed = None;
    let mut tracks = vec![(pictures.clone(), File::open(source)?)];
    let mut before = 0.0;
    if let Some(sound) = own_sound(task) {
        tracks.push((sound.clone(), File::open(source)?));
    } else if let Some(mut mix) = mix(source, &task.order.job.volumes, task.footage().sounds, &task.span)? {
        let file = mixed.insert(Unfinished::new(beside(target))?);
        speak(&mut mix, &file.path, wish, &mut |time| tell(time as f64 / length as f64 * SOUND))?;
        let mut file = File::open(&file.path)?;
        let all = container::read(&mut file)?.unwrap_or_default();
        let Some(sound) = all.into_iter().find(|track| track.content == Content::Sound) else { return Ok(None) };
        tracks.push((sound, file));
        before = SOUND;
    }
    tracks.iter_mut().for_each(|(track, _)| cut(track, task.span.end));
    tracks.retain(|(track, _)| !track.samples.is_empty());

    let mut strands: Vec<Strand<'_>> = tracks.iter_mut().map(|(track, source)| Strand { track, source }).collect();
    let mut out = BufWriter::with_capacity(PIECE, File::create_new(target)?);
    let bytes = container::write(&mut out, &mut strands, &mut |share| {
        tell(before + share * (1.0 - before));
        wish.check()
    })?;
    Ok(Some(Made { bytes, size: task.footage().size, seconds: seconds(length) }))
}

/// For the sound, as long as it is on its way.
fn beside(target: &Path) -> PathBuf {
    let mut name = target.as_os_str().to_owned();
    name.push(".m4a");
    name.into()
}
