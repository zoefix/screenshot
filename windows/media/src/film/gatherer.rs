//! Puts together what the encoders deliver, until there is a piece of a movie.

use std::sync::Arc;

use super::parameters::Parameters;
use super::piece::{Blocks, Part, Piece, Sample, Spares};
use super::track::{PICTURE_SCALE, STRETCH};
use crate::failure::{Failure, Outcome};
use crate::plan::RATE;

/// When a piece is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rhythm {
    /// Twice in a second, so that a sudden end costs less than one, even if the encoder holds some of it back.
    Steady,
    /// Before every picture that stands for itself, so that each piece can be the first one of a movie.
    Keys,
}

/// Where the pictures come from.
#[derive(Debug)]
pub struct Stream {
    pub parameters: Parameters,
    /// What the encoder says apart from the pictures, if it does. Needed when they come without their parameters.
    pub header: Option<Vec<u8>>,
    pub size: (u32, u32),
}

#[derive(Debug)]
pub struct Gatherer {
    rhythm: Rhythm,
    /// Nothing if there are only sounds.
    stream: Option<Stream>,
    entry: Option<Arc<[u8]>>,
    /// What the encoder puts in front of every sound, in moments.
    lead: u32,
    parts: Vec<Part>,
    /// When the last picture begins. How long it stays is known when the next one comes.
    last: Option<u64>,
}

impl Gatherer {
    pub fn new(rhythm: Rhythm, stream: Option<Stream>, sounds: usize, lead: u32) -> Self {
        let spares = Spares::default();
        let count = usize::from(stream.is_some()) + sounds;
        let part = |_| Part { data: Blocks::new(&spares), ..Part::default() };
        let parts = (0..count).map(part).collect();
        Self { rhythm, stream, entry: None, lead, parts, last: None }
    }

    /// Of what has not become a piece yet, in bytes.
    pub fn size(&self) -> u64 {
        self.parts.iter().map(|part| part.data.size() as u64).sum()
    }

    /// The next picture of the stream. `time` is that of the movie, and later than all before. Returns the piece that
    /// is over now.
    pub fn add_picture(&mut self, data: &[u8], time: i64) -> Outcome<Option<Piece>> {
        let Some(stream) = &mut self.stream else { return Ok(None) };
        let is_key = stream.parameters.is_key(data);
        // Nobody can show a picture that refers to others which are not there.
        if self.last.is_none() && !is_key {
            return Ok(None);
        }
        // The first one is there from the beginning.
        let begin = self.last.map_or(0, |last| units(time).max(last + 1));
        self.end_picture(begin);
        let piece = self.is_over(begin, is_key).then(|| self.take(Some(begin)));
        let size = self.keep(data)?;
        let part = &mut self.parts[0];
        if part.samples.is_empty() {
            part.start = begin;
        }
        part.samples.push(Sample { duration: 0, size, is_key });
        self.last = Some(begin);
        Ok(piece)
    }

    /// Returns how many bytes the picture takes in the file.
    fn keep(&mut self, data: &[u8]) -> Outcome<u32> {
        let Some(stream) = &mut self.stream else { return Ok(0) };
        let target = &mut self.parts[0].data;
        let before = target.size();
        let mut result = stream.parameters.repack(data, target);
        if result.is_ok() && self.entry.is_none() {
            if !stream.parameters.are_complete() {
                let header = stream.header.take().unwrap_or_default();
                result = stream.parameters.repack(&header, &mut Blocks::default()).and(result);
            }
            if stream.parameters.are_complete() {
                self.entry = Some(stream.parameters.entry(stream.size).into());
            } else {
                result = Err(Failure::new("write the movie", "the encoder does not say how to read its pictures"));
            }
        }
        if result.is_err() {
            drop(target.split_off(before));
        }
        result.map(|size| size as u32)
    }

    /// The next stretch of a sound. All of them follow each other without gaps. Without pictures, returns the piece
    /// that is over now.
    pub fn add_sound(&mut self, sound: usize, data: &[u8]) -> Option<Piece> {
        let first = usize::from(self.stream.is_some());
        let part = self.parts.get_mut(first + sound)?;
        part.data.add(data);
        part.samples.push(Sample { duration: STRETCH, size: data.len() as u32, is_key: true });
        (first == 0 && part.length() >= u64::from(RATE)).then(|| self.take(None))
    }

    /// The rest. The last picture stays until `end`.
    pub fn finish(&mut self, end: i64) -> Option<Piece> {
        match self.last {
            Some(last) => self.end_picture(units(end).max(last + 1)),
            None if self.stream.is_some() => return None,
            None => {}
        }
        let is_empty = self.parts.iter().all(|part| part.samples.is_empty());
        (!is_empty).then(|| self.take(None))
    }

    fn end_picture(&mut self, end: u64) {
        let sample = self.parts.first_mut().and_then(|part| part.samples.last_mut());
        if let Some((last, sample)) = self.last.zip(sample) {
            sample.duration = (end - last) as u32;
        }
    }

    fn is_over(&self, now: u64, is_key: bool) -> bool {
        let part = &self.parts[0];
        !part.samples.is_empty()
            && match self.rhythm {
                Rhythm::Steady => now - part.start >= u64::from(PICTURE_SCALE) / 2,
                Rhythm::Keys => is_key,
            }
    }

    /// Everything there is. If every piece can be the first one, the sounds are parted at `end`.
    fn take(&mut self, end: Option<u64>) -> Piece {
        let first = usize::from(self.stream.is_some());
        let parts = self.parts.iter_mut().enumerate().map(|(index, part)| {
            let count = match end {
                Some(end) if index >= first && self.rhythm == Rhythm::Keys => stretches_before(end, self.lead, part),
                _ => part.samples.len(),
            };
            let samples = part.samples.split_off(count);
            let size: usize = part.samples.iter().map(|sample| sample.size as usize).sum();
            let data = part.data.split_off(size);
            let next = Part { start: part.start + part.length(), samples, data };
            std::mem::replace(part, next)
        });
        Piece { entry: self.entry.clone(), parts: parts.collect() }
    }
}

/// How many stretches of a sound are over when the next piece begins, at this time of the movie. That one gets the
/// stretch in which it begins.
fn stretches_before(time: u64, lead: u32, part: &Part) -> usize {
    let needed = moments_at(time) + u64::from(lead);
    let before = needed.saturating_sub(part.start) / u64::from(STRETCH);
    part.samples.len().min(before as usize)
}

/// From the units of a movie to moments of a sound.
pub fn moments_at(time: u64) -> u64 {
    time * u64::from(RATE) / u64::from(PICTURE_SCALE)
}

/// From the clock to the units of a movie, which are those of its pictures.
pub fn units(time: i64) -> u64 {
    // 90,000 of them are 10,000,000 of the clock.
    (time.max(0) as u64 * 9 + 500) / 1000
}

#[cfg(test)]
mod tests {
    use screenshot_recording::Codec;

    use super::*;
    use crate::clock::SECOND;

    const KEY: [u8; 20] = [0, 0, 1, 0x67, 100, 0, 51, 0, 0, 1, 0x68, 0xee, 1, 1, 0, 0, 1, 0x65, 9, 9];
    const OTHER: [u8; 5] = [0, 0, 1, 0x41, 9];

    fn gatherer(rhythm: Rhythm, sounds: usize) -> Gatherer {
        let stream = Stream { parameters: Parameters::new(Codec::H264), header: None, size: (64, 64) };
        Gatherer::new(rhythm, Some(stream), sounds, 0)
    }

    #[test]
    fn times_do_not_drift() {
        assert_eq!((units(SECOND / 60), units(SECOND), units(-5)), (1500, 90_000, 0));
        assert_eq!(units(3600 * SECOND), 3600 * 90_000);
    }

    #[test]
    fn a_piece_is_over_after_half_a_second() {
        let mut gatherer = gatherer(Rhythm::Steady, 1);
        let mut pieces = Vec::new();
        for index in 0..50 {
            let time = index * SECOND / 20;
            let picture = if index % 20 == 0 { &KEY[..] } else { &OTHER[..] };
            pieces.extend(gatherer.add_picture(picture, time).unwrap());
            assert!(gatherer.add_sound(0, &[1, 2, 3]).is_none());
        }
        assert!(gatherer.size() > 0);
        pieces.extend(gatherer.finish(50 * SECOND / 20));
        assert_eq!(gatherer.size(), 0);
        let counts: Vec<_> =
            pieces.iter().map(|piece| (piece.parts[0].samples.len(), piece.parts[1].samples.len())).collect();
        assert_eq!(counts, [(10, 10); 5]);
        assert_eq!(pieces[2].parts[0].start, 90_000);
        assert_eq!(pieces[2].parts[1].start, 20 * 1024);
        assert!(pieces.iter().flat_map(|piece| &piece.parts[0].samples).all(|sample| sample.duration == 4500));
        // Four bytes say how long each of the units is.
        assert_eq!(pieces[0].parts[0].samples[0], Sample { duration: 4500, size: 7, is_key: true });
        assert_eq!(pieces[0].size(), 7 + 9 * 6 + 10 * 3);
        assert_eq!(pieces[4].entry.as_ref().unwrap()[4..8], *b"avc1");
    }

    #[test]
    fn the_first_picture_is_there_from_the_beginning() {
        let mut gatherer = gatherer(Rhythm::Steady, 0);
        assert!(gatherer.add_picture(&OTHER, 0).unwrap().is_none());
        assert!(gatherer.finish(SECOND).is_none());
        gatherer.add_picture(&KEY, SECOND / 10).unwrap();
        gatherer.add_picture(&OTHER, SECOND / 5).unwrap();
        // One that comes at the same time still gets a moment of its own.
        gatherer.add_picture(&OTHER, SECOND / 5).unwrap();
        let part = &gatherer.finish(SECOND).unwrap().parts[0];
        let durations: Vec<u32> = part.samples.iter().map(|sample| sample.duration).collect();
        assert_eq!((part.start, durations), (0, vec![18_000, 1, 71_999]));
    }

    #[test]
    fn a_piece_can_begin_with_every_key() {
        let mut gatherer = gatherer(Rhythm::Keys, 1);
        gatherer.add_picture(&KEY, 0).unwrap();
        // More than a second, because some of it has arrived already.
        (0..50).for_each(|_| assert!(gatherer.add_sound(0, &[1, 2]).is_none()));
        assert!(gatherer.add_picture(&OTHER, 2 * SECOND / 3).unwrap().is_none());
        let first = gatherer.add_picture(&KEY, SECOND).unwrap().unwrap();
        // 48,000 moments are 46.9 stretches.
        assert_eq!((first.parts[1].samples.len(), first.parts[1].data.size()), (46, 92));
        let second = gatherer.finish(2 * SECOND).unwrap();
        assert_eq!((second.parts[1].start, second.parts[1].samples.len()), (46 * 1024, 4));
        assert_eq!((second.parts[0].start, second.parts[0].length()), (90_000, 90_000));
    }

    #[test]
    fn parameters_may_come_apart_from_the_pictures() {
        let bare = [0, 0, 1, 0x65, 9];
        let mut without = gatherer(Rhythm::Steady, 0);
        assert!(without.add_picture(&bare, 0).is_err());
        assert_eq!(without.size(), 0);
        let stream =
            Stream { parameters: Parameters::new(Codec::H264), header: Some(KEY[..14].to_vec()), size: (64, 64) };
        let mut with = Gatherer::new(Rhythm::Steady, Some(stream), 0, 0);
        assert!(with.add_picture(&bare, 0).unwrap().is_none());
        assert_eq!(with.finish(SECOND).unwrap().size(), 6);
    }

    #[test]
    fn sounds_alone_make_pieces_as_well() {
        let mut gatherer = Gatherer::new(Rhythm::Steady, None, 1, 0);
        let pieces = (0..100).filter_map(|_| gatherer.add_sound(0, &[5])).count();
        assert_eq!(pieces, 2);
        let rest = gatherer.finish(0).unwrap();
        assert_eq!((rest.parts[0].start, rest.parts[0].samples.len()), (94 * 1024, 6));
        assert!(gatherer.finish(0).is_none() && gatherer.add_sound(1, &[5]).is_none());
    }
}
