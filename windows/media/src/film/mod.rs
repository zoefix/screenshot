//! A movie file of our own.
//!
//! While a movie is made, every second goes to the disk as a piece that says itself what is in it, so a sudden end
//! costs the last one and nothing else. When the movie is finished, an index of all pieces comes behind them, and then
//! sixteen bytes at the beginning change: what was free room there becomes the head of a box that reaches up to the
//! index. For players this is a normal movie then, in which the pieces are nothing but data, and no part of it was
//! written twice.
//!
//! The system has a writer for pieces as well, but it takes only one sound next to the pictures, and no HEVC.

mod boxes;
mod fragment;
mod gatherer;
mod notes;
mod parameters;
mod piece;
mod repair;
mod scan;
mod table;
#[cfg(test)]
mod testing;
mod track;

use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};

use self::boxes::Boxes;
use self::table::Table;
use self::track::{PICTURE_SCALE, describe_movie};

pub use self::gatherer::{Gatherer, Rhythm, Stream, moments_at, units};
pub use self::parameters::Parameters;
pub use self::piece::{Blocks, Part, Piece, Sample};
pub use self::repair::{Rescued, repair, rescue};
pub use self::track::{Kind, Track};
use crate::plan::Written;

/// Where the sixteen bytes are that change at the end, right behind the kind of the file.
const SWITCH: u64 = 32;
const ROOM: usize = 16;

/// Where a movie goes.
pub trait Medium: Read + Write + Seek {
    /// Takes away everything behind this place.
    fn cut(&mut self, length: u64) -> io::Result<()>;
}

impl Medium for File {
    fn cut(&mut self, length: u64) -> io::Result<()> {
        self.set_len(length)
    }
}

/// A movie that is being written.
#[derive(Debug)]
pub struct Film<M> {
    medium: M,
    tracks: Vec<Track>,
    tables: Vec<Table>,
    /// Where the next piece goes. Everything before it is whole.
    place: u64,
    /// How many pieces there are.
    count: u32,
}

impl<M: Medium> Film<M> {
    /// The pictures come first, if there are any.
    pub fn new(medium: M, tracks: Vec<Track>) -> Self {
        let tables = tracks.iter().map(|_| Table::default()).collect();
        Self { medium, tracks, tables, place: 0, count: 0 }
    }

    /// What is in the file by now.
    pub fn bytes(&self) -> u64 {
        self.place
    }

    /// If this fails, the movie is as it was before, and can still be finished.
    pub fn add(&mut self, piece: &Piece) -> io::Result<()> {
        let result = self.write(piece);
        if result.is_err() {
            // A part of a piece would be in the way of everything that follows.
            let _ = self.medium.cut(self.place);
        }
        result
    }

    fn write(&mut self, piece: &Piece) -> io::Result<()> {
        self.medium.seek(SeekFrom::Start(self.place))?;
        let mut place = self.place;
        if place == 0 {
            if let (Some(track), Some(entry)) = (self.tracks.first_mut(), &piece.entry) {
                track.entry = entry.to_vec();
            }
            let opening = self.opening();
            self.medium.write_all(&opening)?;
            place += opening.len() as u64;
        }
        let head = fragment::head(self.count + 1, piece);
        self.medium.write_all(&head)?;
        place += head.len() as u64;
        for bytes in piece.parts.iter().flat_map(|part| part.data.parts()) {
            self.medium.write_all(bytes)?;
        }
        for (table, part) in self.tables.iter_mut().zip(&piece.parts) {
            table.add(place, &part.samples);
            place += part.data.size() as u64;
        }
        self.place = place;
        self.count += 1;
        Ok(())
    }

    /// Makes a normal movie of it. Without an `end`, in units of the movie, it goes on as long as its first track.
    pub fn finish(&mut self, end: Option<u64>) -> io::Result<Written> {
        if self.count == 0 {
            return Err(io::Error::other("there is nothing in it"));
        }
        // Something may be there that was cut short.
        self.medium.cut(self.place)?;
        let length = end.unwrap_or_else(|| self.length());
        let index = self.index(length);
        let result =
            self.write_at(self.place, &index).and_then(|()| self.write_at(SWITCH, &cover(self.place - SWITCH)));
        if let Err(error) = result {
            let _ = self.medium.cut(self.place);
            return Err(error);
        }
        Ok(self.written(self.place + index.len() as u64, length))
    }

    fn write_at(&mut self, place: u64, bytes: &[u8]) -> io::Result<()> {
        self.medium.seek(SeekFrom::Start(place))?;
        self.medium.write_all(bytes)
    }

    fn written(&self, bytes: u64, length: u64) -> Written {
        let has_pictures = self.tracks.first().is_some_and(|track| track.kind != Kind::Sound);
        let pictures = if has_pictures { self.tables.first().map_or(0, Table::count) } else { 0 };
        Written { bytes, pictures, seconds: length as f64 / f64::from(PICTURE_SCALE) }
    }

    /// Of the first track, in units of the movie.
    fn length(&self) -> u64 {
        let first = self.tracks.first().zip(self.tables.first());
        first.map_or(0, |(track, table)| track.shown(table.length(), u64::MAX))
    }

    /// What comes before the first piece.
    fn opening(&self) -> Vec<u8> {
        let count = self.tracks.len() as u32;
        let has_pictures = self.tracks.first().is_some_and(|track| track.kind != Kind::Sound);
        let mut boxes = Boxes::default();
        boxes.add(b"ftyp", |inner| {
            inner.bytes(if has_pictures {
                b"isom\0\0\x02\0isomiso6mp41mp42"
            } else {
                b"M4A \0\0\x02\0M4A isomiso6mp42"
            });
        });
        boxes.add(b"free", |room| room.zeros(ROOM - 8));
        boxes.add(b"moov", |movie| {
            describe_movie(0, count, movie);
            for (number, track) in (1..).zip(&self.tracks) {
                track.describe(number, &Table::default(), None, movie);
            }
            movie.add(b"mvex", |extends| {
                for number in 1..=count {
                    extends.add_full(b"trex", 0, 0, |usual| usual.u32s(&[number, 1, 0, 0, 0]));
                }
            });
        });
        boxes.into_bytes()
    }

    /// Where everything is, for players that know nothing about pieces.
    fn index(&self, length: u64) -> Vec<u8> {
        let samples: u64 = self.tables.iter().map(Table::count).sum();
        let pieces = u64::from(self.count) * self.tables.len() as u64;
        let mut boxes = Boxes::with_room((samples * 12 + pieces * 20 + 4096) as usize);
        boxes.add(b"moov", |movie| {
            describe_movie(length, self.tracks.len() as u32, movie);
            for ((number, track), table) in (1..).zip(&self.tracks).zip(&self.tables) {
                track.describe(number, table, Some(length), movie);
            }
        });
        boxes.into_bytes()
    }
}

/// The head of a box of data that is so many bytes long.
fn cover(size: u64) -> [u8; ROOM] {
    let mut head = *b"\0\0\0\x01mdat\0\0\0\0\0\0\0\0";
    head[8..].copy_from_slice(&size.to_be_bytes());
    head
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::testing::{Listed, film, listed_by_index, listed_by_pieces, names, piece};
    use super::*;

    #[test]
    fn begins_with_room_for_a_change() {
        let mut film = film(1);
        film.add(&piece(0, 3, &[2])).unwrap();
        let bytes = film.medium.into_inner();
        assert_eq!(names(&bytes), ["ftyp", "free", "moov", "moof", "mdat"]);
        assert_eq!(bytes[..32], *b"\0\0\0\x20ftypisom\0\0\x02\0isomiso6mp41mp42");
        assert_eq!(bytes[32..48], *b"\0\0\0\x10free\0\0\0\0\0\0\0\0");
        assert_eq!(film.place, bytes.len() as u64);
    }

    #[test]
    fn ends_as_a_normal_movie() {
        let mut film = film(2);
        for index in 0..3 {
            film.add(&piece(index, 30, &[47, 46])).unwrap();
        }
        let before = film.place;
        let written = film.finish(None).unwrap();
        let bytes = film.medium.into_inner();
        assert_eq!(written, Written { bytes: bytes.len() as u64, pictures: 90, seconds: 3.0 });
        assert_eq!(names(&bytes), ["ftyp", "mdat", "moov"]);
        assert_eq!(bytes[32..48], cover(before - 32));
        assert_eq!(cover(0x1_0000_0002), *b"\0\0\0\x01mdat\0\0\0\x01\0\0\0\x02");
    }

    #[test]
    fn both_forms_tell_the_same() {
        let mut film = film(2);
        for index in 0..5 {
            film.add(&piece(index, 24, &[47, 0])).unwrap();
        }
        film.finish(None).unwrap();
        let bytes = film.medium.into_inner();
        let (index, pieces) = (listed_by_index(&bytes), listed_by_pieces(&bytes));
        assert_eq!(index, pieces);
        assert_eq!([index[0].len(), index[1].len(), index[2].len()], [120, 235, 0]);
        // Each sample is where the index says, and nowhere else.
        for (track, samples) in index.iter().enumerate() {
            for Listed { place, size, number, .. } in samples {
                let data = &bytes[*place as usize..][..*size as usize];
                assert!(data.iter().all(|byte| *byte == testing::mark(track, *number)), "{track}: {number}");
            }
        }
    }

    #[test]
    fn a_movie_of_sound_has_no_pictures() {
        let track = Track::sound(&[0x11, 0x90], 160_000, 0);
        let mut film = Film::new(Cursor::new(Vec::new()), vec![track]);
        let mut sound = piece(0, 1, &[60]);
        sound.parts.remove(0);
        film.add(&sound).unwrap();
        let written = film.finish(Some(90_000)).unwrap();
        assert_eq!((written.pictures, written.seconds), (0, 1.0));
        assert_eq!(film.medium.get_ref()[8..12], *b"M4A ");
    }

    #[test]
    fn nothing_cannot_be_finished() {
        assert!(film(0).finish(None).is_err());
    }

    /// Takes only so many bytes.
    #[derive(Debug)]
    struct Small(Cursor<Vec<u8>>, u64);

    impl Read for Small {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            self.0.read(buffer)
        }
    }

    impl Seek for Small {
        fn seek(&mut self, place: SeekFrom) -> io::Result<u64> {
            self.0.seek(place)
        }
    }

    impl Write for Small {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            if self.0.position() + bytes.len() as u64 > self.1 {
                return Err(io::ErrorKind::StorageFull.into());
            }
            self.0.write(bytes)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl Medium for Small {
        fn cut(&mut self, length: u64) -> io::Result<()> {
            self.0.cut(length)
        }
    }

    #[test]
    fn a_full_disk_does_not_harm_what_is_there() {
        let whole = film(1);
        let mut film = Film::new(Small(Cursor::new(Vec::new()), 20_000), whole.tracks);
        let mut count = 0;
        while film.add(&piece(count, 30, &[47])).is_ok() {
            count += 1;
        }
        assert!(count > 1);
        assert_eq!(film.medium.0.get_ref().len() as u64, film.place);
        // There is room for the index again.
        film.medium.1 = 200_000;
        assert_eq!(film.finish(None).unwrap().pictures, count * 30);
        let bytes = film.medium.0.into_inner();
        assert_eq!(listed_by_index(&bytes), listed_by_pieces(&bytes));
    }
}
