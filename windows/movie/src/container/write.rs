//! Puts tracks from several files together in a new one. Whoever plays it over a network can begin at once, because the
//! index comes first. That is possible because everything is known before the first byte is written.

use std::io::{self, ErrorKind, Read, Seek, SeekFrom, Write};

use super::boxes::Boxes;
use super::track::{Content, Edit, Sample, Track};
use crate::span::SECOND;
use crate::trouble::Trouble;

/// Units in each second for the movie as a whole. Sounds have as many moments.
const SCALE: u32 = 48_000;

/// Everything is upright and as large as it is, in the form of the file.
const UPRIGHT: [u32; 9] = [0x1_0000, 0, 0, 0, 0x1_0000, 0, 0, 0, 0x4000_0000];

/// A track, and the file that its samples are in.
pub struct Strand<'a> {
    pub track: &'a Track,
    pub source: &'a mut dyn Source,
}

pub trait Source: Read + Seek {}

impl<T: Read + Seek> Source for T {}

/// Samples that follow each other in the new file: about a second of a track, so that whoever plays it never has to
/// look far for the pictures and the sounds of the same time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Chunk {
    strand: usize,
    time: i64,
    first: usize,
    count: usize,
    /// Of all of its samples.
    bytes: u64,
    /// From the beginning of the file.
    offset: u64,
}

/// Returns the length of the file. `tell` hears again and again how much is done, from 0 to 1, and can put an end to
/// it.
pub fn write(
    out: &mut impl Write,
    strands: &mut [Strand<'_>],
    tell: &mut dyn FnMut(f64) -> Result<(), Trouble>,
) -> Result<u64, Trouble> {
    let tracks: Vec<&Track> = strands.iter().map(|strand| strand.track).collect();
    let mut chunks: Vec<Chunk> = tracks.iter().enumerate().flat_map(|(index, track)| chunks(index, track)).collect();
    chunks.sort_by_key(|chunk| (chunk.time, chunk.strand));
    let payload: u64 = chunks.iter().map(|chunk| chunk.bytes).sum();

    let mut start = Boxes::default();
    describe_file(&mut start);
    let is_long = payload > u64::from(u32::MAX - 8);
    // The index always takes as much room, whatever is in it.
    let length = start.0.len() + index(&tracks, &chunks).0.len() + if is_long { 16 } else { 8 };
    let mut offset = length as u64;
    for chunk in &mut chunks {
        chunk.offset = offset;
        offset += chunk.bytes;
    }
    start.bytes(&index(&tracks, &chunks).0);
    start.u32(if is_long { 1 } else { payload as u32 + 8 });
    start.bytes(b"mdat");
    if is_long {
        start.u64(payload + 16);
    }
    out.write_all(&start.0)?;

    let mut done = 0;
    for chunk in &chunks {
        tell(done as f64 / payload.max(1) as f64)?;
        let Strand { track, source } = &mut strands[chunk.strand];
        copy(&track.samples[chunk.first..][..chunk.count], *source, out)?;
        done += chunk.bytes;
    }
    out.flush()?;
    Ok(offset)
}

fn chunks(strand: usize, track: &Track) -> Vec<Chunk> {
    let mut chunks: Vec<Chunk> = Vec::new();
    let (mut time, mut next) = (0_u64, 0_u64);
    for (index, sample) in track.samples.iter().enumerate() {
        if time >= next {
            chunks.push(Chunk { strand, time: track.time(time), first: index, count: 0, bytes: 0, offset: 0 });
            next = time + u64::from(track.scale);
        }
        if let Some(chunk) = chunks.last_mut() {
            chunk.count += 1;
            chunk.bytes += u64::from(sample.size);
        }
        time += u64::from(sample.duration);
    }
    chunks
}

/// Samples that follow each other in their file already are copied in one go.
fn copy(samples: &[Sample], source: &mut dyn Source, out: &mut impl Write) -> io::Result<()> {
    let mut samples = samples.iter().peekable();
    while let Some(sample) = samples.next() {
        let mut length = u64::from(sample.size);
        while let Some(next) = samples.next_if(|next| next.offset == sample.offset + length) {
            length += u64::from(next.size);
        }
        source.seek(SeekFrom::Start(sample.offset))?;
        if io::copy(&mut Read::take(&mut *source, length), out)? != length {
            return Err(ErrorKind::UnexpectedEof.into());
        }
    }
    Ok(())
}

fn describe_file(boxes: &mut Boxes) {
    boxes.add(b"ftyp", |inside| {
        inside.bytes(b"isom");
        inside.u32(0x200);
        inside.bytes(b"isomiso2mp41");
    });
}

fn index(tracks: &[&Track], chunks: &[Chunk]) -> Boxes {
    let mut boxes = Boxes::default();
    boxes.add(b"moov", |index| {
        let length = tracks.iter().map(|track| units(track.length())).max().unwrap_or(0);
        let version = version(length);
        index.add_full(b"mvhd", version, 0, |header| {
            // Nobody has to know when it was made.
            header.long(version, 0);
            header.long(version, 0);
            header.u32(SCALE);
            header.long(version, length);
            // As fast and as loud as it is.
            header.u32(0x1_0000);
            header.u16(0x100);
            header.zeros(10);
            UPRIGHT.into_iter().for_each(|number| header.u32(number));
            header.zeros(24);
            header.u32(tracks.len() as u32 + 1);
        });
        for (number, track) in tracks.iter().enumerate() {
            index.add(b"trak", |contents| describe(contents, number, track, chunks));
        }
    });
    boxes
}

fn describe(boxes: &mut Boxes, number: usize, track: &Track, chunks: &[Chunk]) {
    let length = units(track.length());
    let is_sound = track.content == Content::Sound;
    let long = version(length);
    // It is there, and it is part of the movie.
    boxes.add_full(b"tkhd", long, 0b111, |header| {
        header.long(long, 0);
        header.long(long, 0);
        header.u32(number as u32 + 1);
        header.u32(0);
        header.long(long, length);
        header.zeros(12);
        header.u16(if is_sound { 0x100 } else { 0 });
        header.u16(0);
        header.bytes(&track.shape);
    });
    if track.edit != Edit::default() {
        boxes.add(b"edts", |edits| describe_edit(edits, track));
    }
    boxes.add(b"mdia", |media| {
        let length: u64 = track.samples.iter().map(|sample| u64::from(sample.duration)).sum();
        let long = version(length);
        media.add_full(b"mdhd", long, 0, |header| {
            header.long(long, 0);
            header.long(long, 0);
            header.u32(track.scale);
            header.long(long, length);
            header.u16(track.language);
            header.u16(0);
        });
        media.add_full(b"hdlr", 0, 0, |handler| {
            handler.u32(0);
            handler.bytes(if is_sound { b"soun" } else { b"vide" });
            handler.zeros(12);
            handler.bytes(if is_sound { b"Sound\0" } else { b"Video\0" });
        });
        media.add(b"minf", |about| {
            if is_sound {
                about.add_full(b"smhd", 0, 0, |header| header.zeros(4));
            } else {
                about.add_full(b"vmhd", 0, 1, |header| header.zeros(8));
            }
            about.add(b"dinf", |place| {
                place.add_full(b"dref", 0, 0, |list| {
                    list.u32(1);
                    // In this very file.
                    list.add_full(b"url ", 0, 1, |_| {});
                });
            });
            about.add(b"stbl", |tables| describe_samples(tables, number, track, chunks));
        });
    });
}

fn describe_edit(boxes: &mut Boxes, track: &Track) {
    let Edit { delay, start, .. } = track.edit;
    let (delay, length) = (units(delay), units(track.length() - delay));
    // The beginning has a sign, so it needs a bit more.
    let version = version(delay.max(length).max(start.saturating_mul(2)));
    boxes.add_full(b"elst", version, 0, |list| {
        list.u32(if delay > 0 { 2 } else { 1 });
        if delay > 0 {
            list.long(version, delay);
            list.long(version, u64::MAX);
            list.u32(0x1_0000);
        }
        list.long(version, length);
        list.long(version, start);
        list.u32(0x1_0000);
    });
}

fn describe_samples(boxes: &mut Boxes, strand: usize, track: &Track, chunks: &[Chunk]) {
    let samples = &track.samples;
    boxes.add_full(b"stsd", 0, 0, |table| {
        table.u32(1);
        table.bytes(&track.description);
    });
    boxes.add_full(b"stts", 0, 0, |table| add_runs(table, samples.iter().map(|sample| sample.duration)));
    if samples.iter().any(|sample| !sample.is_key) {
        boxes.add_full(b"stss", 0, 0, |table| {
            let keys = (1..).zip(samples).filter(|(_, sample)| sample.is_key).map(|(number, _)| number);
            let keys: Vec<u32> = keys.collect();
            table.u32(keys.len() as u32);
            keys.into_iter().for_each(|number| table.u32(number));
        });
    }
    if !track.is_in_order() {
        boxes.add_full(b"ctts", 1, 0, |table| add_runs(table, samples.iter().map(|sample| sample.shift as u32)));
    }
    let chunks: Vec<&Chunk> = chunks.iter().filter(|chunk| chunk.strand == strand).collect();
    boxes.add_full(b"stsc", 0, 0, |table| {
        // Only where there are more or fewer of them than before.
        let is_new = |index: usize| index == 0 || chunks[index].count != chunks[index - 1].count;
        let runs: Vec<usize> = (0..chunks.len()).filter(|index| is_new(*index)).collect();
        table.u32(runs.len() as u32);
        for index in runs {
            table.u32(index as u32 + 1);
            table.u32(chunks[index].count as u32);
            table.u32(1);
        }
    });
    boxes.add_full(b"stsz", 0, 0, |table| {
        table.u32(0);
        table.u32(samples.len() as u32);
        samples.iter().for_each(|sample| table.u32(sample.size));
    });
    boxes.add_full(b"co64", 0, 0, |table| {
        table.u32(chunks.len() as u32);
        chunks.iter().for_each(|chunk| table.u64(chunk.offset));
    });
}

/// How often each number follows itself, and the number.
fn add_runs(table: &mut Boxes, numbers: impl Iterator<Item = u32>) {
    let mut runs: Vec<(u32, u32)> = Vec::new();
    for number in numbers {
        match runs.last_mut() {
            Some((count, last)) if *last == number => *count += 1,
            _ => runs.push((1, number)),
        }
    }
    table.u32(runs.len() as u32);
    for (count, number) in runs {
        table.u32(count);
        table.u32(number);
    }
}

/// Of the movie as a whole.
fn units(time: i64) -> u64 {
    let second = SECOND as u128;
    ((u128::from(time.max(0).unsigned_abs()) * u128::from(SCALE) + second / 2) / second) as u64
}

/// The one that has room for this number.
fn version(number: u64) -> u8 {
    u8::from(number > u64::from(u32::MAX))
}
