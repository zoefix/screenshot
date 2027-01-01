//! Reads what a movie of ours says about itself. Nothing in the file is taken for granted: it may have been cut short
//! anywhere, and it may not be ours at all.

use std::io::{self, SeekFrom};

use super::Medium;
use super::fragment::{KEY, SAYS_ALL};
use super::piece::Sample;
use super::track::{Kind, Track};

/// No box that is read into memory is larger, in bytes.
const LARGEST: u64 = 16 << 20;

/// A box in a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Found {
    pub name: [u8; 4],
    /// Where what is in it begins and ends.
    pub start: u64,
    pub end: u64,
}

/// The box at this place of a file that is so many bytes long. None if nothing is there, or only a part of one.
pub fn look(medium: &mut impl Medium, place: u64, length: u64) -> io::Result<Option<Found>> {
    let left = length.saturating_sub(place);
    if left < 8 {
        return Ok(None);
    }
    let (mut head, mut large) = ([0; 8], [0; 8]);
    medium.seek(SeekFrom::Start(place))?;
    medium.read_exact(&mut head)?;
    let [size @ .., a, b, c, d] = head;
    let (start, size) = match u32::from_be_bytes(size) {
        1 if left < 16 => return Ok(None),
        1 => {
            medium.read_exact(&mut large)?;
            (place + 16, u64::from_be_bytes(large))
        }
        size => (place + 8, u64::from(size)),
    };
    let end = place.checked_add(size).filter(|end| (start..=length).contains(end));
    Ok(end.map(|end| Found { name: [a, b, c, d], start, end }))
}

/// What is in a box. None if it is larger than any of ours.
pub fn read(medium: &mut impl Medium, found: &Found) -> io::Result<Option<Vec<u8>>> {
    let size = found.end - found.start;
    if size > LARGEST {
        return Ok(None);
    }
    let mut bytes = vec![0; size as usize];
    medium.seek(SeekFrom::Start(found.start))?;
    medium.read_exact(&mut bytes)?;
    Ok(Some(bytes))
}

/// Numbers that begin with their highest byte, one after the other.
struct Numbers<'a>(&'a [u8]);

impl Numbers<'_> {
    fn skip(&mut self, bytes: usize) -> Option<()> {
        self.0 = self.0.get(bytes..)?;
        Some(())
    }

    fn u32(&mut self) -> Option<u32> {
        let (first, rest) = self.0.split_first_chunk()?;
        self.0 = rest;
        Some(u32::from_be_bytes(*first))
    }

    fn u64(&mut self) -> Option<u64> {
        let (first, rest) = self.0.split_first_chunk()?;
        self.0 = rest;
        Some(u64::from_be_bytes(*first))
    }
}

/// The boxes that follow each other, as far as they are whole.
fn boxes(data: &[u8]) -> impl Iterator<Item = ([u8; 4], &[u8])> {
    let mut rest = data;
    std::iter::from_fn(move || {
        let size = Numbers(rest).u32()? as usize;
        let name = *rest.get(4..)?.first_chunk()?;
        let inner = rest.get(8..size)?;
        rest = &rest[size..];
        Some((name, inner))
    })
}

/// What is in a box within others.
fn inner<'a>(data: &'a [u8], path: &[[u8; 4]]) -> Option<&'a [u8]> {
    path.iter().try_fold(data, |data, wanted| boxes(data).find(|(name, _)| name == wanted).map(|(_, inner)| inner))
}

/// What the beginning of a movie says about its tracks.
pub fn tracks(movie: &[u8]) -> Option<Vec<Track>> {
    let all = boxes(movie).filter(|(name, _)| name == b"trak");
    let tracks: Vec<Track> = (1..).zip(all).map(|(number, (_, data))| track(number, data)).collect::<Option<_>>()?;
    (!tracks.is_empty()).then_some(tracks)
}

fn track(number: u32, data: &[u8]) -> Option<Track> {
    let (header, media) = (inner(data, &[*b"tkhd"])?, inner(data, &[*b"mdia"])?);
    let mut numbers = Numbers(header);
    numbers.skip(12)?;
    if numbers.u32()? != number {
        return None;
    }
    let [a, b, _, _, c, d, _, _] = *header.last_chunk()?;
    let handler = inner(media, &[*b"hdlr"])?;
    let kind = match handler.get(8..12)? {
        b"vide" => {
            Kind::Pictures { width: u16::from_be_bytes([a, b]).into(), height: u16::from_be_bytes([c, d]).into() }
        }
        b"soun" => Kind::Sound,
        _ => return None,
    };
    let name = handler.get(24..)?.split(|byte| *byte == 0).next()?;
    let entry = inner(media, &[*b"minf", *b"stbl", *b"stsd"])?.get(8..).filter(|entry| boxes(entry).count() == 1)?;
    let lead = inner(data, &[*b"edts", *b"elst"]).map_or(Some(0), |edits| {
        let mut numbers = Numbers(edits);
        numbers.skip(12)?;
        numbers.u32()
    })?;
    let track = Track { kind, entry: entry.to_vec(), lead, name: String::from_utf8_lossy(name).into_owned() };
    let mut numbers = Numbers(inner(media, &[*b"mdhd"])?);
    numbers.skip(12)?;
    (numbers.u32()? == track.scale()).then_some(track)
}

/// What a piece has of one track.
#[derive(Debug, PartialEq, Eq)]
pub struct Run {
    /// Its place among the tracks.
    pub track: usize,
    /// When it begins, in units of the track.
    pub start: u64,
    /// Where its data begin, from the beginning of the piece.
    pub place: u64,
    pub samples: Vec<Sample>,
}

impl Run {
    /// Of its data, in bytes.
    pub fn size(&self) -> u64 {
        self.samples.iter().map(|sample| u64::from(sample.size)).sum()
    }
}

/// What a piece says about itself. None if it is not one of ours.
pub fn runs(piece: &[u8]) -> Option<Vec<Run>> {
    boxes(piece).filter(|(name, _)| name == b"traf").map(|(_, part)| run(part)).collect()
}

fn run(part: &[u8]) -> Option<Run> {
    let mut header = Numbers(inner(part, &[*b"tfhd"])?);
    header.skip(4)?;
    let track = (header.u32()? as usize).checked_sub(1)?;
    let mut time = Numbers(inner(part, &[*b"tfdt"])?);
    time.skip(4)?;
    let start = time.u64()?;
    let mut list = Numbers(inner(part, &[*b"trun"])?);
    if list.u32()? != SAYS_ALL {
        return None;
    }
    let (count, place) = (list.u32()? as usize, list.u32()?.into());
    if list.0.len() != count.checked_mul(12)? {
        return None;
    }
    let sample = |_| Some(Sample { duration: list.u32()?, size: list.u32()?, is_key: list.u32()? == KEY });
    let samples = (0..count).map(sample).collect::<Option<_>>()?;
    Some(Run { track, start, place, samples })
}
