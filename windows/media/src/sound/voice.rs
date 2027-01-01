//! One sound of a movie, on its way from whoever hears it to the file.

use super::aac::{Aac, Deliver};
use super::{LEAD, LEAST};
use crate::clock::SECOND;
use crate::failure::Outcome;
use crate::film::Track;
use crate::lane::Lane;
use crate::plan::{Moment, RATE};

#[derive(Debug)]
pub struct Voice {
    encoder: Aac,
    lane: Lane,
}

impl Voice {
    pub fn open(bit_rate: u32) -> Outcome<Self> {
        Ok(Self { encoder: Aac::open(bit_rate)?, lane: Lane::default() })
    }

    /// What a file says about it.
    pub fn track(&self) -> Track {
        Track::sound(&self.encoder.parameters, self.encoder.bit_rate, LEAD)
    }

    /// `time` is that of the movie.
    pub fn add(&mut self, sound: &[Moment], time: i64, deliver: &mut Deliver<'_>) -> Outcome<()> {
        let Self { encoder, lane } = self;
        lane.add(sound, time, &mut |sound| encoder.add(sound, deliver))
    }

    /// Nothing more is to be heard until `time`, where the movie ends.
    pub fn finish(&mut self, time: i64, deliver: &mut Deliver<'_>) -> Outcome<()> {
        let Self { encoder, lane } = self;
        let least = LEAST as i64 * SECOND / i64::from(RATE);
        lane.fill(time.max(least), &mut |sound| encoder.add(sound, deliver))?;
        encoder.finish(deliver)
    }
}
