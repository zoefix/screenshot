//! The sounds of a movie, as numbers that can be mixed.

use std::path::Path;

use screenshot_media::At;
use windows::Win32::Media::MediaFoundation::{
    IMFSample, MF_MT_ALL_SAMPLES_INDEPENDENT, MF_MT_AUDIO_AVG_BYTES_PER_SECOND, MF_MT_AUDIO_BITS_PER_SAMPLE,
    MF_MT_AUDIO_BLOCK_ALIGNMENT, MF_MT_AUDIO_NUM_CHANNELS, MF_MT_AUDIO_SAMPLES_PER_SECOND, MFAudioFormat_Float,
    MFMediaType_Audio,
};

use super::stream::{Piece, Stream, kind, sounds};
use crate::sound::{Line, Mix, Moment, RATE, Track, audible, moments};
use crate::span::Span;
use crate::trouble::Trouble;

/// Bytes of a moment.
const WIDTH: u32 = 8;

/// One of the sounds, from the beginning of a span on.
pub struct Ear {
    stream: Stream,
    line: Line,
    /// Of the span, in the time of the movie.
    start: i64,
    is_over: bool,
}

/// All sounds that are to be heard as one. Nothing when there are none.
pub fn mix(source: &Path, volumes: &[f64], count: usize, span: &Span) -> Result<Option<Mix<Ear>>, Trouble> {
    let wanted = audible(count, volumes);
    if wanted.is_empty() {
        return Ok(None);
    }
    let numbers = sounds(source)?;
    let ears = wanted.into_iter().filter_map(|(index, volume)| Some((*numbers.get(index)?, volume)));
    let ears = ears.map(|(number, volume)| Ok((Ear::new(source, number, span)?, volume)));
    let ears = ears.collect::<Result<Vec<_>, Trouble>>()?;
    Ok((!ears.is_empty()).then(|| Mix::new(ears, span)))
}

impl Ear {
    fn new(source: &Path, number: u32, span: &Span) -> Result<Self, Trouble> {
        let step = "describe the sound";
        let stream = Stream::open(source, number, None)?;
        let wanted = kind(&MFMediaType_Audio, &MFAudioFormat_Float)?;
        // SAFETY: Nobody else has this object yet.
        unsafe {
            for (key, number) in [
                (&MF_MT_AUDIO_SAMPLES_PER_SECOND, RATE),
                (&MF_MT_AUDIO_NUM_CHANNELS, 2),
                (&MF_MT_AUDIO_BITS_PER_SAMPLE, 32),
                (&MF_MT_AUDIO_BLOCK_ALIGNMENT, WIDTH),
                (&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, RATE * WIDTH),
                (&MF_MT_ALL_SAMPLES_INDEPENDENT, 1),
            ] {
                wanted.SetUINT32(key, number).at(step)?;
            }
        }
        stream.convert(&wanted)?;
        if span.start > 0 {
            stream.seek(span.start)?;
        }
        Ok(Self { stream, line: Line::default(), start: span.start, is_over: false })
    }
}

impl Track for Ear {
    fn read(&mut self, sound: &mut [Moment]) -> Result<(), Trouble> {
        while !self.is_over && !self.line.has(sound.len()) {
            match self.stream.next()? {
                Some(Piece { sample, time, .. }) => self.line.add(moments(time - self.start), &numbers(&sample)?),
                None => self.is_over = true,
            }
        }
        self.line.take(sound);
        Ok(())
    }
}

fn numbers(sample: &IMFSample) -> Result<Vec<Moment>, Trouble> {
    let step = "read a sound";
    let (mut first, mut length) = (std::ptr::null_mut(), 0);
    // SAFETY: Between both calls the memory does not change, and it is as long as it says.
    unsafe {
        let buffer = sample.ConvertToContiguousBuffer().at(step)?;
        buffer.Lock(&mut first, None, Some(&mut length)).at(step)?;
        let bytes: &[u8] = if length > 0 { std::slice::from_raw_parts(first, length as usize) } else { &[] };
        let sides = bytes.as_chunks::<4>().0.as_chunks::<2>().0;
        let sound = sides.iter().map(|sides| sides.map(level)).collect();
        buffer.Unlock().at(step)?;
        Ok(sound)
    }
}

/// Whatever is no number is silence, or it would be everywhere after the next addition.
fn level(bytes: [u8; 4]) -> f32 {
    let level = f32::from_le_bytes(bytes);
    if level.is_finite() { level } else { 0.0 }
}
