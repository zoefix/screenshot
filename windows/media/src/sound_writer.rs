//! Writes files with nothing but sound.

use std::fs::File;
use std::path::Path;

use crate::failure::{At, Failure, Outcome};
use crate::film::{Film, Gatherer, Piece, Rhythm, units};
use crate::plan::{Moment, RATE, Written};
use crate::sound::{LEAD, Voice};

/// Writes an M4A, as fast as sound comes in.
#[derive(Debug)]
pub struct SoundWriter {
    voice: Voice,
    gatherer: Gatherer,
    film: Film<File>,
    /// How many moments there are.
    count: u64,
}

impl SoundWriter {
    /// The bit rate is the nearest one that there is, in bits per second.
    pub fn create(file: &Path, bit_rate: u32) -> Outcome<Self> {
        let voice = Voice::open(bit_rate)?;
        let film = Film::new(File::create(file).at("create the file")?, vec![voice.track()]);
        Ok(Self { voice, gatherer: Gatherer::new(Rhythm::Seconds, None, 1, LEAD), film, count: 0 })
    }

    /// Goes right behind what came before.
    pub fn add(&mut self, sound: &[Moment]) -> Outcome<()> {
        let (time, mut pieces) = (time(self.count), Vec::new());
        let gatherer = &mut self.gatherer;
        self.voice.add(sound, time, &mut |data| pieces.extend(gatherer.add_sound(0, data)))?;
        self.count += sound.len() as u64;
        self.write(&pieces)
    }

    pub fn finish(mut self) -> Outcome<Written> {
        if self.count == 0 {
            return Err(Failure::new("write a sound", "there is none"));
        }
        let (end, mut pieces) = (time(self.count), Vec::new());
        let gatherer = &mut self.gatherer;
        self.voice.finish(end, &mut |data| pieces.extend(gatherer.add_sound(0, data)))?;
        pieces.extend(self.gatherer.finish(end));
        self.write(&pieces)?;
        self.film.finish(Some(units(end))).at("finish the file")
    }

    fn write(&mut self, pieces: &[Piece]) -> Outcome<()> {
        pieces.iter().try_for_each(|piece| self.film.add(piece)).at("write the file")
    }
}

/// How long so many moments are.
fn time(count: u64) -> i64 {
    (u128::from(count) * crate::clock::SECOND as u128 / u128::from(RATE)) as i64
}
