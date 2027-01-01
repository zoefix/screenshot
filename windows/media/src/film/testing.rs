//! Movies for the tests, and a small reader that shares nothing with what writes them.

use std::io::{self, Cursor};
use std::sync::Arc;

use super::piece::{Blocks, Part, Piece, Sample};
use super::track::{STRETCH, Track};
use super::{Film, Medium};

impl Medium for Cursor<Vec<u8>> {
    fn cut(&mut self, length: u64) -> io::Result<()> {
        self.get_mut().truncate(length as usize);
        Ok(())
    }
}

/// Pictures and so many sounds, in memory.
pub fn film(sounds: usize) -> Film<Cursor<Vec<u8>>> {
    let sound = |index| Track { name: format!("sound {index}"), ..Track::sound(&[0x11, 0x90], 160_000, 0) };
    let tracks = [Track::pictures((640, 360))].into_iter().chain((0..sounds).map(sound)).collect();
    Film::new(Cursor::default(), tracks)
}

/// The byte that a sample is full of.
pub fn mark(track: usize, number: u64) -> u8 {
    (track as u64 * 50 + number * 7 + 1) as u8
}

/// The second with this number, with so many pictures and so many stretches of each sound.
pub fn piece(index: u64, pictures: u64, sounds: &[u64]) -> Piece {
    let part = |track: usize, count: u64, duration: u32| {
        let first = index * count;
        let mut data = Blocks::default();
        let mut samples = Vec::new();
        for number in first..first + count {
            let size = 20 + (number * 13 % 90) as u32;
            data.add(&vec![mark(track, number); size as usize]);
            samples.push(Sample { duration, size, is_key: track > 0 || number.is_multiple_of(40) });
        }
        Part { start: first * u64::from(duration), samples, data }
    };
    let mut parts = vec![part(0, pictures, (90_000 / pictures) as u32)];
    parts.extend((1..).zip(sounds).map(|(track, count)| part(track, *count, STRETCH)));
    Piece { entry: Some(Arc::from(&b"\0\0\0\x0cavc1test"[..])), parts }
}

/// A sample as a player sees it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub number: u64,
    pub place: u64,
    pub size: u64,
    pub start: u64,
    pub duration: u64,
    pub is_key: bool,
}

/// A box: its name, where what is in it begins, and that itself.
type Found<'a> = (String, usize, &'a [u8]);

/// The boxes that follow each other, until nothing is left.
fn boxes(data: &[u8]) -> Vec<Found<'_>> {
    let (mut found, mut place) = (Vec::new(), 0);
    while place < data.len() {
        let (head, size) = match number(data, place, 4) as usize {
            1 => (16, number(data, place + 8, 8) as usize),
            size => (8, size),
        };
        let name = String::from_utf8(data[place + 4..place + 8].to_vec()).unwrap();
        found.push((name, place + head, &data[place + head..place + size]));
        place += size;
    }
    assert_eq!(place, data.len());
    found
}

pub fn names(data: &[u8]) -> Vec<String> {
    boxes(data).into_iter().map(|(name, ..)| name).collect()
}

fn number(data: &[u8], place: usize, bytes: usize) -> u64 {
    data[place..place + bytes].iter().fold(0, |sum, byte| sum << 8 | u64::from(*byte))
}

/// What is in a box within others. Empty if there is none.
fn inner<'a>(data: &'a [u8], path: &str) -> &'a [u8] {
    path.split('/').fold(data, |data, wanted| {
        boxes(data).into_iter().find(|(name, ..)| name == wanted).map(|(_, _, inner)| inner).unwrap_or_default()
    })
}

/// All samples of each track, by the index at the end.
pub fn listed_by_index(bytes: &[u8]) -> Vec<Vec<Listed>> {
    let all = boxes(bytes);
    let (name, _, movie) = all.last().unwrap();
    assert_eq!(name, "moov");
    boxes(movie).into_iter().filter(|(name, ..)| name == "trak").map(|(_, _, track)| listed(track)).collect()
}

/// The entries of a list, each of which has so many values. `skip` bytes come before their number.
fn list(track: &[u8], name: &str, skip: usize, values: usize) -> Vec<Vec<u64>> {
    let data = inner(track, &format!("mdia/minf/stbl/{name}"));
    if data.is_empty() {
        return Vec::new();
    }
    let (count, entries) = (number(data, 4 + skip, 4) as usize, &data[8 + skip..]);
    if count == 0 {
        assert!(entries.is_empty());
        return Vec::new();
    }
    let width = entries.len() / count / values;
    assert_eq!(entries.len(), count * values * width);
    let entry = |entry: &[u8]| entry.chunks(width).map(|value| number(value, 0, width)).collect();
    entries.chunks(values * width).map(entry).collect()
}

fn listed(track: &[u8]) -> Vec<Listed> {
    let has_keys = !inner(track, "mdia/minf/stbl/stss").is_empty();
    let keys = list(track, "stss", 0, 1).concat();
    let sizes = list(track, "stsz", 4, 1).concat();
    let durations = list(track, "stts", 0, 2).into_iter().flat_map(|entry| vec![entry[1]; entry[0] as usize]);
    let mut durations = durations.collect::<Vec<u64>>().into_iter();
    let runs = list(track, "stsc", 0, 3);
    let (mut listed, mut start) = (Vec::new(), 0);
    for (chunk, first) in (1..).zip(list(track, "co64", 0, 1).concat()) {
        let count = runs.iter().rfind(|entry| entry[0] <= chunk).unwrap()[1];
        let mut place = first;
        for _ in 0..count {
            let (number, duration) = (listed.len() as u64, durations.next().unwrap());
            let size = sizes[listed.len()];
            let is_key = !has_keys || keys.contains(&(number + 1));
            listed.push(Listed { number, place, size, start, duration, is_key });
            start += duration;
            place += size;
        }
    }
    assert_eq!((listed.len(), durations.next()), (sizes.len(), None));
    assert_eq!(number(inner(track, "mdia/mdhd"), 16, 4), start);
    listed
}

/// The same by what the pieces say, whether the movie is finished or not.
pub fn listed_by_pieces(bytes: &[u8]) -> Vec<Vec<Listed>> {
    let all = boxes(bytes);
    let end = if all[1].0 == "mdat" { all[1].1 + all[1].2.len() } else { bytes.len() };
    let pieces = boxes(&bytes[48..end]);
    let mut listed = vec![Vec::new(); names(pieces[0].2).iter().filter(|name| *name == "trak").count()];
    for (_, start, piece) in pieces.iter().filter(|(name, ..)| name == "moof") {
        for (_, _, part) in boxes(piece).iter().filter(|(name, ..)| name == "traf") {
            let track: &mut Vec<Listed> = &mut listed[number(inner(part, "tfhd"), 4, 4) as usize - 1];
            let (mut time, run) = (number(inner(part, "tfdt"), 4, 8), inner(part, "trun"));
            // Places count from the beginning of the piece.
            let mut place = (48 + start - 8) as u64 + number(run, 8, 4);
            assert_eq!(run.len() as u64, 12 + number(run, 4, 4) * 12);
            for entry in run[12..].chunks(12) {
                let (duration, size) = (number(entry, 0, 4), number(entry, 4, 4));
                let is_key = entry[8] == 2;
                track.push(Listed { number: track.len() as u64, place, size, start: time, duration, is_key });
                time += duration;
                place += size;
            }
        }
    }
    listed
}
