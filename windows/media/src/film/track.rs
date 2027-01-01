//! What a movie says about each of its tracks, at its beginning and at its end.

use super::boxes::{Boxes, version_for};
use super::table::Table;
use crate::plan::RATE;

/// Units in a second. Pictures of all common rates are a whole number of them apart.
pub const PICTURE_SCALE: u32 = 90_000;
/// Moments in a stretch of compressed sound.
pub const STRETCH: u32 = 1024;

/// The matrix of a picture that is neither turned nor moved.
const UPRIGHT: [u32; 9] = [0x1_0000, 0, 0, 0, 0x1_0000, 0, 0, 0, 0x4000_0000];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Pictures { width: u32, height: u32 },
    Sound,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Track {
    pub kind: Kind,
    /// Tells a decoder what the samples are. A box of its own, which is empty until the first picture has come.
    pub entry: Vec<u8>,
    /// What the encoder puts in front of a sound, in moments. Players leave it out.
    pub lead: u32,
    /// For programs that list the tracks, and for the one who finds the movie again.
    pub name: String,
}

impl Track {
    pub fn pictures((width, height): (u32, u32)) -> Self {
        Self { kind: Kind::Pictures { width, height }, entry: Vec::new(), lead: 0, name: String::new() }
    }

    /// `parameters` are what the encoder says to a decoder.
    pub fn sound(parameters: &[u8], bit_rate: u32, lead: u32) -> Self {
        Self { kind: Kind::Sound, entry: sound_entry(parameters, bit_rate), lead, name: String::new() }
    }

    /// Units in a second.
    pub fn scale(&self) -> u32 {
        match self.kind {
            Kind::Pictures { .. } => PICTURE_SCALE,
            Kind::Sound => RATE,
        }
    }

    /// How much of it can be seen or heard in a movie of this length, in units of the movie. `length` is that of all of
    /// its samples, in its own units.
    pub fn shown(&self, length: u64, movie: u64) -> u64 {
        let heard = length.saturating_sub(self.lead.into());
        (heard * u64::from(PICTURE_SCALE) / u64::from(self.scale())).min(movie)
    }

    /// `movie` is the length of the movie in its own units, or nothing as long as nobody knows it.
    pub fn describe(&self, number: u32, table: &Table, movie: Option<u64>, boxes: &mut Boxes) {
        let shown = self.shown(table.length(), movie.unwrap_or(0));
        let (width, height) = match self.kind {
            Kind::Pictures { width, height } => (width, height),
            Kind::Sound => (0, 0),
        };
        boxes.add(b"trak", |track| {
            let version = version_for(shown);
            // It is enabled, and a part of the movie and of its preview.
            track.add_full(b"tkhd", version, 7, |header| {
                header.time(version, 0);
                header.time(version, 0);
                header.u32s(&[number, 0]);
                header.time(version, shown);
                header.zeros(8);
                header.u16s(&[0, 0, if self.kind == Kind::Sound { 0x100 } else { 0 }, 0]);
                header.u32s(&UPRIGHT);
                header.u32s(&[width << 16, height << 16]);
            });
            // A sound is a little longer than the movie, because its stretches all have the same length.
            if self.kind == Kind::Sound && (movie.is_some() || self.lead > 0) {
                track.add(b"edts", |edits| {
                    edits.add_full(b"elst", version, 0, |list| {
                        list.u32s(&[1]);
                        list.time(version, shown);
                        list.time(version, self.lead.into());
                        list.u32s(&[0x1_0000]);
                    });
                });
            }
            track.add(b"mdia", |media| self.describe_media(table, media));
        });
    }

    fn describe_media(&self, table: &Table, media: &mut Boxes) {
        let version = version_for(table.length());
        media.add_full(b"mdhd", version, 0, |header| {
            header.time(version, 0);
            header.time(version, 0);
            header.u32s(&[self.scale()]);
            header.time(version, table.length());
            // No language.
            header.u16s(&[0x55c4, 0]);
        });
        let kind = if self.kind == Kind::Sound { b"soun" } else { b"vide" };
        media.add_full(b"hdlr", 0, 0, |handler| {
            handler.zeros(4);
            handler.bytes(kind);
            handler.zeros(12);
            handler.bytes(self.name.as_bytes());
            handler.zeros(1);
        });
        media.add(b"minf", |inner| {
            if self.kind == Kind::Sound {
                inner.add_full(b"smhd", 0, 0, |header| header.zeros(4));
            } else {
                inner.add_full(b"vmhd", 0, 1, |header| header.zeros(8));
            }
            inner.add(b"dinf", |place| {
                place.add_full(b"dref", 0, 0, |list| {
                    list.u32s(&[1]);
                    // In the same file.
                    list.add_full(b"url ", 0, 1, |_| {});
                });
            });
            inner.add(b"stbl", |list| self.list_samples(table, list));
        });
    }

    /// As long as there are pieces, nothing is in here but what the samples are.
    fn list_samples(&self, table: &Table, list: &mut Boxes) {
        list.add_full(b"stsd", 0, 0, |entries| {
            entries.u32s(&[1]);
            entries.bytes(&self.entry);
        });
        list.add_full(b"stts", 0, 0, |times| {
            let durations = table.samples().map(|sample| sample.duration);
            times.list(grouped(durations), |times, (count, duration)| times.u32s(&[count, duration]));
        });
        if table.samples().any(|sample| !sample.is_key) {
            list.add_full(b"stss", 0, 0, |keys| {
                let keyed = (1..).zip(table.samples()).filter(|(_, sample)| sample.is_key);
                keys.list(keyed, |keys, (number, _)| keys.u32s(&[number]));
            });
        }
        list.add_full(b"stsc", 0, 0, |runs| {
            let mut next = 1;
            let changes = grouped(table.runs().map(|(_, count)| count)).map(move |(same, count)| {
                let first = next;
                next += same;
                (first, count)
            });
            runs.list(changes, |runs, (first, count)| runs.u32s(&[first, count, 1]));
        });
        list.add_full(b"stsz", 0, 0, |sizes| {
            sizes.u32s(&[0]);
            sizes.list(table.samples(), |sizes, sample| sizes.u32s(&[sample.size]));
        });
        list.add_full(b"co64", 0, 0, |places| places.list(table.runs(), |places, (place, _)| places.u64s(&[place])));
    }
}

/// Equal values that follow each other: how many of them there are, and the value.
fn grouped(values: impl Iterator<Item = u32>) -> impl Iterator<Item = (u32, u32)> {
    let mut values = values.peekable();
    std::iter::from_fn(move || {
        let value = values.next()?;
        let mut count = 1;
        while values.next_if_eq(&value).is_some() {
            count += 1;
        }
        Some((count, value))
    })
}

/// What a movie says about itself before it speaks of its tracks.
pub fn describe_movie(length: u64, tracks: u32, boxes: &mut Boxes) {
    let version = version_for(length);
    boxes.add_full(b"mvhd", version, 0, |header| {
        header.time(version, 0);
        header.time(version, 0);
        header.u32s(&[PICTURE_SCALE]);
        header.time(version, length);
        header.u32s(&[0x1_0000]);
        header.u16s(&[0x100, 0]);
        header.zeros(8);
        header.u32s(&UPRIGHT);
        header.zeros(24);
        header.u32s(&[tracks + 1]);
    });
}

fn sound_entry(parameters: &[u8], bit_rate: u32) -> Vec<u8> {
    let mut boxes = Boxes::default();
    boxes.add(b"mp4a", |entry| {
        entry.zeros(6);
        entry.u16s(&[1]);
        entry.zeros(8);
        // Two sides with 16 bits.
        entry.u16s(&[2, 16, 0, 0]);
        entry.u32s(&[RATE << 16]);
        entry.add_full(b"esds", 0, 0, |stream| {
            let own = 2 + parameters.len();
            let decoder = 13 + own;
            stream.bytes(&[3, (3 + 2 + decoder + 3) as u8, 0, 0, 0]);
            // AAC, a stream of sound.
            stream.bytes(&[4, decoder as u8, 0x40, 0x15, 0, 0, 0]);
            stream.u32s(&[bit_rate, bit_rate]);
            stream.bytes(&[5, parameters.len() as u8]);
            stream.bytes(parameters);
            stream.bytes(&[6, 1, 2]);
        });
    });
    boxes.into_bytes()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::film::piece::Sample;

    /// Where a box begins. Its name comes only once.
    fn find(bytes: &[u8], name: &[u8; 4]) -> usize {
        bytes.windows(4).position(|window| window == name).unwrap() - 4
    }

    fn described(track: &Track, table: &Table, movie: Option<u64>) -> Vec<u8> {
        let mut boxes = Boxes::default();
        track.describe(1, table, movie, &mut boxes);
        boxes.into_bytes()
    }

    #[test]
    fn describes_a_sound() {
        let entry = Track::sound(&[0x11, 0x90], 160_000, 0).entry;
        let expected = b"\0\0\0\x4bmp4a\0\0\0\0\0\0\0\x01\0\0\0\0\0\0\0\0\0\x02\0\x10\0\0\0\0\xbb\x80\0\0\
            \0\0\0\x27esds\0\0\0\0\x03\x19\0\0\0\x04\x11\x40\x15\0\0\0\0\x02\x71\0\0\x02\x71\0\
            \x05\x02\x11\x90\x06\x01\x02";
        assert_eq!(entry, expected);
    }

    #[test]
    fn lists_what_changes() {
        assert!(grouped([5, 5, 5, 2, 5].into_iter()).eq([(3, 5), (1, 2), (1, 5)]));
        assert_eq!(grouped(std::iter::empty()).count(), 0);
    }

    #[test]
    fn lists_all_samples() {
        let sample = |duration, size, is_key| Sample { duration, size, is_key };
        let mut table = Table::default();
        table.add(1000, &[sample(1500, 90, true), sample(1500, 10, false)]);
        table.add(2000, &[sample(1500, 11, false), sample(1501, 12, true)]);
        table.add(3000, &[sample(1500, 13, false)]);
        let bytes = described(&Track::pictures((640, 360)), &table, Some(7501));
        let list = &bytes[find(&bytes, b"stts")..];
        let expected: &[u8] =
            b"\0\0\0\x28stts\0\0\0\0\0\0\0\x03\0\0\0\x03\0\0\x05\xdc\0\0\0\x01\0\0\x05\xdd\0\0\0\x01\0\0\x05\xdc\
            \0\0\0\x18stss\0\0\0\0\0\0\0\x02\0\0\0\x01\0\0\0\x04\
            \0\0\0\x28stsc\0\0\0\0\0\0\0\x02\0\0\0\x01\0\0\0\x02\0\0\0\x01\0\0\0\x03\0\0\0\x01\0\0\0\x01\
            \0\0\0\x28stsz\0\0\0\0\0\0\0\0\0\0\0\x05\0\0\0\x5a\0\0\0\x0a\0\0\0\x0b\0\0\0\x0c\0\0\0\x0d\
            \0\0\0\x28co64\0\0\0\0\0\0\0\x03\0\0\0\0\0\0\x03\xe8\0\0\0\0\0\0\x07\xd0\0\0\0\0\0\0\x0b\xb8";
        assert_eq!(list, expected);
        assert!(!bytes.windows(4).any(|window| window == b"edts"));
    }

    #[test]
    fn a_sound_is_as_long_as_the_movie() {
        let mut table = Table::default();
        table.add(100, &[Sample { duration: STRETCH, size: 1, is_key: true }; 100]);
        // A second and a half of the two seconds and a bit that are there.
        let bytes = described(&Track::sound(&[0x11, 0x90], 160_000, 1024), &table, Some(135_000));
        let edit = find(&bytes, b"edts");
        let expected = b"\0\0\0\x24edts\0\0\0\x1celst\0\0\0\0\0\0\0\x01\0\x02\x0f\x58\0\0\x04\0\0\x01\0\0";
        assert_eq!(bytes[edit..edit + 36], *expected);
        // It may also end before the movie does.
        let bytes = described(&Track::sound(&[0x11, 0x90], 160_000, 0), &table, Some(900_000));
        let edit = find(&bytes, b"elst");
        assert_eq!(bytes[edit + 16..edit + 20], 192_000_u32.to_be_bytes());
        assert!(!bytes.windows(4).any(|window| window == b"stss"));
    }

    #[test]
    fn endless_movies_have_times_with_more_room() {
        let mut table = Table::default();
        let long = Sample { duration: u32::MAX, size: 1, is_key: true };
        table.add(1, &[long, long]);
        let length = table.length();
        let bytes = described(&Track::pictures((2, 2)), &table, Some(length));
        let (header, media) = (find(&bytes, b"tkhd"), find(&bytes, b"mdhd"));
        assert_eq!((bytes[header + 3], bytes[header + 8]), (104, 1));
        assert_eq!(bytes[header + 36..header + 44], length.to_be_bytes());
        assert_eq!((bytes[media + 3], bytes[media + 8]), (44, 1));
        assert_eq!(bytes[media + 32..media + 40], length.to_be_bytes());
    }
}
