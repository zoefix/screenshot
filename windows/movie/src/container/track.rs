//! A track: pictures or sounds, where each of them is, and when it is there.

use super::boxes::{Bytes, Kind};
use crate::span::SECOND;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Content {
    Pictures,
    Sound,
    /// Such as chapters or the time of day.
    Other,
}

/// Part of a track, and when it is played.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Edit {
    /// Nothing is there before that. In units of 100 ns, like the length.
    pub delay: i64,
    /// Where the part begins, in the units of the track. What comes before that is only there for the decoder.
    pub start: u64,
    /// How long the part is. Nothing for all of the rest.
    pub length: Option<i64>,
}

/// A picture, or a short piece of a sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sample {
    /// From the beginning of its file.
    pub offset: u64,
    pub size: u32,
    /// In the units of the track.
    pub duration: u32,
    /// How much later it is shown than decoded.
    pub shift: i32,
    /// It stands for itself, so that a player can begin with it.
    pub is_key: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Track {
    pub content: Content,
    /// Units in each second.
    pub scale: u32,
    pub language: u16,
    /// How a picture is turned, and how large it is shown, as it is in the file.
    pub shape: [u8; 44],
    /// What a decoder has to know: a box of its own, whose kind is that of the codec.
    pub description: Vec<u8>,
    pub edit: Edit,
    /// In the order in which they are decoded.
    pub samples: Vec<Sample>,
}

impl Track {
    /// That of its codec.
    pub fn kind(&self) -> Kind {
        let mut description = Bytes(&self.description);
        description.take(4).and_then(|_| description.array()).unwrap_or_default()
    }

    /// In pixels. Nothing for a description that is too short for that.
    pub fn picture_size(&self) -> Option<(u32, u32)> {
        let mut description = Bytes(&self.description);
        // Length and kind, and then what has no meaning any more.
        description.take(32)?;
        Some((description.u16()?.into(), description.u16()?.into()))
    }

    /// Until the end of the last sample that is played.
    pub fn length(&self) -> i64 {
        let all: u64 = self.samples.iter().map(|sample| u64::from(sample.duration)).sum();
        let length = self.time(all.saturating_sub(self.edit.start));
        self.edit.delay.saturating_add(self.edit.length.map_or(length, |most| length.min(most)))
    }

    /// In units of 100 ns.
    pub fn time(&self, units: u64) -> i64 {
        let scale = u128::from(self.scale.max(1));
        i64::try_from((u128::from(units) * SECOND as u128 + scale / 2) / scale).unwrap_or(i64::MAX)
    }

    fn units(&self, time: i64) -> u64 {
        let second = SECOND as u128;
        let units = (u128::from(time.max(0).unsigned_abs()) * u128::from(self.scale) + second / 2) / second;
        u64::try_from(units).unwrap_or(u64::MAX)
    }

    /// Whether the samples are shown in the order in which they are decoded. Otherwise some of those after a cut are
    /// needed before it.
    pub fn is_in_order(&self) -> bool {
        self.samples.iter().all(|sample| sample.shift == 0)
    }

    /// Leaves out everything from this time on. Only right for samples in their order.
    pub fn cut(&mut self, end: i64) {
        let end = end.max(self.edit.delay);
        let last = self.edit.start + self.units(end - self.edit.delay);
        let (mut time, mut count) = (0, 0);
        for sample in &mut self.samples {
            if time >= last {
                break;
            }
            let next = time + u64::from(sample.duration);
            // A picture can stay for any time, but a piece of a sound has its length.
            if next > last && self.content == Content::Pictures {
                sample.duration = (last - time) as u32;
            }
            (time, count) = (next, count + 1);
        }
        self.samples.truncate(count);
        let length = end - self.edit.delay;
        self.edit.length = match self.edit.length {
            Some(most) => Some(most.min(length)),
            // They end by themselves.
            None if self.content == Content::Pictures => None,
            None => Some(length),
        };
    }
}
