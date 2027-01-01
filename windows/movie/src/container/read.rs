//! Finds out what is in a file, as far as it says so in a single index. Everything in it is checked, and whatever does
//! not fit together is left to the system.

use std::io::{self, Read, Seek, SeekFrom};

use super::boxes::{Bytes, Inside};
use super::track::{Content, Edit, Sample, Track};
use crate::span::SECOND;

/// Of the whole index, in bytes. That of two hours has less than ten megabytes.
const LONGEST_INDEX: u64 = 1 << 28;
/// Boxes that a file consists of.
const MOST_BOXES: usize = 1_000;
/// In a track: more than a day.
const MOST_SAMPLES: usize = 1 << 23;

/// Once as fast, as the file writes it.
const USUAL_RATE: u32 = 0x1_0000;

/// The tracks of a movie. Nothing when the file is something else, or when it has a form that this code does not know.
pub fn read(file: &mut (impl Read + Seek)) -> io::Result<Option<Vec<Track>>> {
    let length = file.seek(SeekFrom::End(0))?;
    Ok(index(file, length)?.and_then(|index| tracks(Bytes(&index), length)))
}

/// Looks for the box with the index, which may be before or behind everything else.
fn index(file: &mut (impl Read + Seek), length: u64) -> io::Result<Option<Vec<u8>>> {
    let (mut place, mut found) = (0, None);
    for _ in 0..MOST_BOXES {
        if place == length {
            return Ok(found);
        }
        let mut header = [0; 16];
        let header = &mut header[..(length - place).min(16) as usize];
        file.seek(SeekFrom::Start(place))?;
        file.read_exact(header)?;
        let mut header = Bytes(header);
        let (Some(size), Some(kind)) = (header.u32(), header.array::<4>()) else { return Ok(None) };
        let (start, size) = match size {
            0 => (8, length - place),
            1 => (16, header.u64().unwrap_or(0)),
            size => (8, size.into()),
        };
        if size < start || size > length - place {
            return Ok(None);
        }
        match &kind {
            // The pieces of a movie that nobody has finished have an index each.
            b"moof" => return Ok(None),
            b"moov" if size > LONGEST_INDEX => return Ok(None),
            b"moov" => {
                let mut index = vec![0; (size - start) as usize];
                file.seek(SeekFrom::Start(place + start))?;
                file.read_exact(&mut index)?;
                found = Some(index);
            }
            _ => {}
        }
        place += size;
    }
    Ok(None)
}

fn tracks(index: Bytes<'_>, length: u64) -> Option<Vec<Track>> {
    let inside = index.boxes()?;
    if inside.get(b"mvex").is_some() {
        return None;
    }
    let mut header = inside.get(b"mvhd")?;
    let version = header.version()?;
    header.take(if version == 0 { 8 } else { 16 })?;
    let scale = header.u32().filter(|scale| *scale > 0)?;
    inside.0.iter().filter(|(kind, _)| kind == b"trak").map(|(_, contents)| track(*contents, scale, length)).collect()
}

/// `movie_scale` is how many units each second has for the movie as a whole.
fn track(contents: Bytes<'_>, movie_scale: u32, length: u64) -> Option<Track> {
    let inside = contents.boxes()?;
    let media = inside.get(b"mdia")?.boxes()?;
    let about = media.get(b"minf")?.boxes()?;
    let tables = about.get(b"stbl")?.boxes()?;
    let (scale, language) = header(media.get(b"mdhd")?)?;
    let content = content(media.get(b"hdlr")?)?;
    let edit = match inside.get(b"edts") {
        Some(edits) => edits.boxes()?.get(b"elst").map_or(Some(Edit::default()), |list| edit(list, movie_scale))?,
        None => Edit::default(),
    };
    let samples = if content == Content::Other { Vec::new() } else { samples(&tables, length)? };
    if content != Content::Other && !is_self_contained(about.get(b"dinf")?)? {
        return None;
    }
    let description = if content == Content::Other { Vec::new() } else { description(tables.get(b"stsd")?)? };
    Some(Track { content, scale, language, shape: shape(inside.get(b"tkhd")?)?, description, edit, samples })
}

fn shape(mut header: Bytes<'_>) -> Option<[u8; 44]> {
    let version = header.version()?;
    // Dates, the number of the track, how long it is, layers and the volume.
    header.take(if version == 0 { 20 + 16 } else { 32 + 16 })?;
    header.array()
}

/// The units in each second, and the language.
fn header(mut header: Bytes<'_>) -> Option<(u32, u16)> {
    let version = header.version()?;
    header.take(if version == 0 { 8 } else { 16 })?;
    let scale = header.u32().filter(|scale| *scale > 0)?;
    header.long(version)?;
    Some((scale, header.u16()?))
}

fn content(mut handler: Bytes<'_>) -> Option<Content> {
    handler.take(8)?;
    Some(match &handler.array()? {
        b"vide" => Content::Pictures,
        b"soun" => Content::Sound,
        _ => Content::Other,
    })
}

/// Whether the samples are in this very file. Nobody has to look at any other one.
fn is_self_contained(about: Bytes<'_>) -> Option<bool> {
    let mut list = about.boxes()?.get(b"dref")?;
    list.version()?;
    let count = list.u32()?;
    let places = list.boxes()?;
    let is_here = |(_, contents): &(_, Bytes<'_>)| contents.0.get(3).is_some_and(|flags| flags & 1 == 1);
    Some(count == 1 && places.0.len() == 1 && places.0.iter().all(is_here))
}

/// Only a single one, or nobody would know to which of them a sample belongs.
fn description(mut table: Bytes<'_>) -> Option<Vec<u8>> {
    table.version()?;
    let count = table.u32()?;
    let length = Bytes(table.0).u32()? as usize;
    let description = table.take(length)?;
    (count == 1 && length > 8).then(|| description.to_vec())
}

/// Most tracks are played from their beginning to their end, perhaps some time after the movie has begun, and perhaps
/// without what is only there for the decoder.
fn edit(mut list: Bytes<'_>, movie_scale: u32) -> Option<Edit> {
    let version = list.version()?;
    let count = list.u32()?;
    let time = |units: u64| i64::try_from(u128::from(units) * SECOND as u128 / u128::from(movie_scale)).ok();
    let mut edit = Edit::default();
    for index in 0..count {
        let length = time(list.long(version)?)?;
        let start = if version == 0 { i64::from(list.u32()? as i32) } else { list.u64()? as i64 };
        let rate = list.u32()?;
        let is_last = index + 1 == count;
        match u64::try_from(start) {
            // Nothing at first.
            Err(_) if start == -1 && index == 0 && !is_last => edit.delay = length,
            Ok(start) if is_last && rate == USUAL_RATE => {
                (edit.start, edit.length) = (start, Some(length).filter(|length| *length > 0));
            }
            _ => return None,
        }
    }
    Some(edit)
}

fn samples(tables: &Inside<'_>, length: u64) -> Option<Vec<Sample>> {
    let mut samples = sizes(tables.get(b"stsz")?, length)?;
    fill(tables.get(b"stts")?, &mut samples, |sample, duration| sample.duration = duration)?;
    if let Some(table) = tables.get(b"ctts") {
        // Version 1 may have negative ones, and the others never get that large.
        fill(table, &mut samples, |sample, shift| sample.shift = shift as i32)?;
    }
    if let Some(mut keys) = tables.get(b"stss") {
        samples.iter_mut().for_each(|sample| sample.is_key = false);
        keys.version()?;
        for _ in 0..keys.u32()? {
            let number = keys.u32()? as usize;
            samples.get_mut(number.checked_sub(1)?)?.is_key = true;
        }
    }
    let places = match tables.get(b"stco") {
        Some(table) => places(table, |table| table.u32().map(u64::from))?,
        None => places(tables.get(b"co64")?, |table| table.u64())?,
    };
    put(&mut samples, tables.get(b"stsc")?, &places, length)?;
    Some(samples)
}

/// `length` is that of the file, where all of them have to have room.
fn sizes(mut table: Bytes<'_>, length: u64) -> Option<Vec<Sample>> {
    table.version()?;
    let (all, count) = (table.u32()?, table.u32()? as usize);
    if count > MOST_SAMPLES || u64::from(all) * count as u64 > length {
        return None;
    }
    let sample = |size: u32| Sample { offset: 0, size, duration: 0, shift: 0, is_key: true };
    if all > 0 {
        return Some(vec![sample(all); count]);
    }
    let sizes = table.take(count * 4)?.as_chunks::<4>().0;
    Some(sizes.iter().map(|size| sample(u32::from_be_bytes(*size))).collect())
}

/// For a table that has a value for so many samples at a time. It has to have one for each of them, and not more.
fn fill(mut table: Bytes<'_>, samples: &mut [Sample], set: impl Fn(&mut Sample, u32)) -> Option<()> {
    table.version()?;
    let mut rest = samples;
    for _ in 0..table.u32()? {
        let (count, value) = (table.u32()? as usize, table.u32()?);
        let (run, others) = rest.split_at_mut_checked(count)?;
        run.iter_mut().for_each(|sample| set(sample, value));
        rest = others;
    }
    rest.is_empty().then_some(())
}

/// Where the samples are, several of which follow each other at each place.
fn places(mut table: Bytes<'_>, next: impl Fn(&mut Bytes<'_>) -> Option<u64>) -> Option<Vec<u64>> {
    table.version()?;
    let count = table.u32()? as usize;
    if count > MOST_SAMPLES {
        return None;
    }
    (0..count).map(|_| next(&mut table)).collect()
}

/// Finds out where each sample is. `runs` says how many of them there are at each place. `length` is that of the file.
fn put(samples: &mut [Sample], mut runs: Bytes<'_>, places: &[u64], length: u64) -> Option<()> {
    runs.version()?;
    let count = runs.u32()? as usize;
    let mut runs = runs.take(count.checked_mul(12)?)?.as_chunks::<12>().0.iter().map(|run| {
        let mut run = Bytes(run);
        Some((run.u32()? as usize, run.u32()? as usize, run.u32()?))
    });
    let mut rest = samples.iter_mut();
    let mut next = runs.next().flatten();
    if next.is_some_and(|(first, ..)| first != 1) {
        return None;
    }
    let mut each = 0;
    for (number, place) in (1..).zip(places) {
        if let Some((first, count, description)) = next
            && first == number
        {
            if description != 1 {
                return None;
            }
            each = count;
            next = runs.next().flatten();
        }
        let mut offset = *place;
        for _ in 0..each {
            let sample = rest.next()?;
            sample.offset = offset;
            offset = offset.checked_add(sample.size.into()).filter(|end| *end <= length)?;
        }
    }
    rest.next().is_none().then_some(())
}
