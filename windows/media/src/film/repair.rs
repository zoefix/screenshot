//! Finishes a movie that was left behind by a sudden end, from what its pieces say.

use std::fs::File;
use std::io::{self, SeekFrom};
use std::path::Path;

use super::scan::{look, read, runs, tracks};
use super::track::Kind;
use super::{Film, Medium, ROOM, SWITCH};
use crate::failure::{At, Outcome};
use crate::plan::Written;

/// Makes a movie whole that was left behind: cuts off what is incomplete at its end, and finishes it like any other.
/// One that is whole already stays as it is.
pub fn repair(file: &Path) -> Outcome<Written> {
    rescue(file).map(|rescued| rescued.written)
}

/// A movie that was left behind, and is whole now.
#[derive(Debug, Clone, PartialEq)]
pub struct Rescued {
    pub written: Written,
    pub size: (u32, u32),
    /// The names of its sounds, in the order of their tracks.
    pub sounds: Vec<String>,
}

/// The same as `repair`, with all that is known of the movie.
pub fn rescue(file: &Path) -> Outcome<Rescued> {
    let step = "repair the movie";
    let medium = File::options().read(true).write(true).open(file).at(step)?;
    mend(medium).map(|(rescued, _)| rescued).at(step)
}

/// Also returns the movie itself.
fn mend<M: Medium>(medium: M) -> io::Result<(Rescued, M)> {
    let (mut film, whole) = Film::open(medium)?;
    let written = match whole {
        Some(bytes) => film.written(bytes, film.length()),
        None => film.finish(None)?,
    };
    let size = film.tracks.iter().find_map(|track| match track.kind {
        Kind::Pictures { width, height } => Some((width, height)),
        Kind::Sound => None,
    });
    let sounds = film.tracks.iter().filter(|track| track.kind == Kind::Sound).map(|track| track.name.clone());
    Ok((Rescued { written, size: size.unwrap_or_default(), sounds: sounds.collect() }, film.medium))
}

impl<M: Medium> Film<M> {
    /// Finds out what there is of a movie. Also returns how large the file is if it is finished already.
    fn open(mut medium: M) -> io::Result<(Self, Option<u64>)> {
        let strange = || io::Error::new(io::ErrorKind::InvalidData, "it is no movie of this app");
        let length = medium.seek(SeekFrom::End(0))?;
        let kind = look(&mut medium, 0, length)?.filter(|found| found.name == *b"ftyp" && found.end == SWITCH);
        kind.ok_or_else(strange)?;
        let opening = look(&mut medium, SWITCH + ROOM as u64, length)?.filter(|found| found.name == *b"moov");
        let opening = opening.ok_or_else(strange)?;
        let tracks = read(&mut medium, &opening)?.and_then(|movie| tracks(&movie)).ok_or_else(strange)?;
        let mut film = Self::new(medium, tracks);
        film.place = opening.end;
        while film.take_up(length)? {}
        let whole = film.is_finished(length)?.then_some(length);
        Ok((film, whole))
    }

    /// Notes what is in the next piece. Returns false if there is none, or not all of it.
    fn take_up(&mut self, length: u64) -> io::Result<bool> {
        let Some(head) = look(&mut self.medium, self.place, length)?.filter(|found| found.name == *b"moof") else {
            return Ok(false);
        };
        let Some(data) = look(&mut self.medium, head.end, length)?.filter(|found| found.name == *b"mdat") else {
            return Ok(false);
        };
        let Some(runs) = read(&mut self.medium, &head)?.and_then(|piece| runs(&piece)) else { return Ok(false) };
        // Everything follows what was there before, without gaps, and nothing is left over.
        let (mut place, mut next) = (data.start, 0);
        for run in &runs {
            let goes_on = self.tables.get(run.track).is_some_and(|table| table.length() == run.start);
            if run.track < next || !goes_on || self.place + run.place != place {
                return Ok(false);
            }
            place += run.size();
            next = run.track + 1;
        }
        if place != data.end {
            return Ok(false);
        }
        let mut place = data.start;
        for run in &runs {
            self.tables[run.track].add(place, &run.samples);
            place += run.size();
        }
        self.place = data.end;
        self.count += 1;
        Ok(true)
    }

    /// Whether nothing is missing behind the last piece, and players know where to look for it.
    fn is_finished(&mut self, length: u64) -> io::Result<bool> {
        let cover = look(&mut self.medium, SWITCH, length)?;
        let index = look(&mut self.medium, self.place, length)?;
        Ok(cover.is_some_and(|found| found.name == *b"mdat" && found.end == self.place)
            && index.is_some_and(|found| found.name == *b"moov" && found.end == length))
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::super::testing::{film, listed_by_index, listed_by_pieces, piece};
    use super::*;

    /// Four seconds with a sound: as long as it is made, and when it is finished.
    fn movies() -> (Vec<u8>, Vec<u8>) {
        let mut film = film(1);
        for index in 0..4 {
            film.add(&piece(index, 30, &[47])).unwrap();
        }
        let unfinished = film.medium.get_ref().clone();
        film.finish(None).unwrap();
        (unfinished, film.medium.into_inner())
    }

    fn mended(bytes: &[u8]) -> io::Result<(Rescued, Vec<u8>)> {
        mend(Cursor::new(bytes.to_vec())).map(|(rescued, medium)| (rescued, medium.into_inner()))
    }

    #[test]
    fn a_movie_without_an_end_gets_the_same_one() {
        let (unfinished, finished) = movies();
        let (rescued, bytes) = mended(&unfinished).unwrap();
        assert!(bytes == finished);
        assert_eq!(rescued.written, Written { bytes: finished.len() as u64, pictures: 120, seconds: 4.0 });
        assert_eq!((rescued.size, rescued.sounds), ((640, 360), vec!["sound 0".to_owned()]));
    }

    #[test]
    fn a_whole_movie_stays_as_it_is() {
        let (_, finished) = movies();
        let (rescued, bytes) = mended(&finished).unwrap();
        assert!(bytes == finished);
        assert_eq!(rescued.written, Written { bytes: finished.len() as u64, pictures: 120, seconds: 4.0 });
    }

    #[test]
    fn whatever_is_cut_short_at_the_end_goes() {
        let (unfinished, finished) = movies();
        let last = unfinished.windows(4).rposition(|name| name == b"moof").unwrap() - 4;
        // At any place of the last piece, and once in the middle of the index.
        for length in (last + 1..unfinished.len()).step_by(97).chain([unfinished.len() - 1]) {
            let (rescued, bytes) = mended(&unfinished[..length]).unwrap();
            assert_eq!(rescued.written.pictures, 90, "{length}");
            assert_eq!(listed_by_index(&bytes), listed_by_pieces(&bytes));
        }
        let (rescued, bytes) = mended(&finished[..unfinished.len() + 50]).unwrap();
        assert!(rescued.written.pictures == 120 && bytes == finished);
        // The index is there, but the beginning has not changed yet.
        let mut almost = finished.clone();
        almost[32..48].copy_from_slice(&unfinished[32..48]);
        assert!(mended(&almost).unwrap().1 == finished);
    }

    #[test]
    fn emptiness_behind_the_last_piece_does_not_matter() {
        let (unfinished, finished) = movies();
        let bytes = [unfinished.as_slice(), &[0; 5000]].concat();
        assert!(mended(&bytes).unwrap().1 == finished);
    }

    #[test]
    fn other_files_are_left_alone() {
        let (unfinished, _) = movies();
        for bytes in [&b""[..], b"hello", &[0; 1000], &unfinished[..40], &unfinished[16..]] {
            assert!(mended(bytes).is_err());
        }
        // There is a beginning, but no piece.
        let first = unfinished.windows(4).position(|name| name == b"moof").unwrap() - 4;
        assert!(mended(&unfinished[..first]).is_err());
    }

    #[test]
    fn nonsense_does_no_harm() {
        let (unfinished, _) = movies();
        let mut dice = 7_u32;
        for _ in 0..2000 {
            let mut bytes = unfinished.clone();
            for _ in 0..3 {
                dice = dice.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let place = (dice >> 4) as usize % bytes.len();
                bytes[place] = (dice >> 24) as u8;
            }
            // Whatever comes out, it does not fall over.
            if let Ok((rescued, _)) = mended(&bytes) {
                assert!(rescued.written.pictures <= 120);
            }
        }
    }
}
