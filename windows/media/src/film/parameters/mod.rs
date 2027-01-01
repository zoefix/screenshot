//! Encoders deliver a stream that explains itself again and again. In a file the explanations have a place of their own
//! at the beginning, and the pictures come without them.

mod hevc;
mod nal;

use screenshot_recording::Codec;

use self::nal::{kinds, units};
use super::boxes::Boxes;
use super::piece::Blocks;
use crate::failure::{Failure, Outcome};

/// Whatever is longer or shorter than this explains nothing.
const SENSIBLE: std::ops::RangeInclusive<usize> = 4..=u16::MAX as usize;

/// What a decoder has to know before the first picture, gathered from the stream.
#[derive(Debug, Clone)]
pub struct Parameters {
    codec: Codec,
    sets: Vec<Vec<u8>>,
}

enum Kind {
    /// One of the parameters, by its place.
    Set(usize),
    /// Only says that a picture begins, or fills up a stream that has to have a certain rate.
    Filling,
    /// A part of a picture that stands for itself.
    Key,
    /// A part of any other picture.
    Picture,
    Other,
}

/// What a unit is, by its first byte.
fn kind(codec: Codec, first: u8) -> Kind {
    match codec {
        Codec::H264 => match first & 31 {
            7 => Kind::Set(0),
            8 => Kind::Set(1),
            // The last one belongs to movies in several layers, which this is not. Some encoders put it in front of every
            // picture all the same, and then the decoder of Windows shows each of them one too late.
            9 | 12 | 14 => Kind::Filling,
            5 => Kind::Key,
            1..=4 => Kind::Picture,
            _ => Kind::Other,
        },
        Codec::Hevc => match (first >> 1) & 63 {
            kind @ 32..=34 => Kind::Set(usize::from(kind) - 32),
            35 | 38 => Kind::Filling,
            16..=23 => Kind::Key,
            0..=31 => Kind::Picture,
            _ => Kind::Other,
        },
    }
}

impl Parameters {
    pub fn new(codec: Codec) -> Self {
        let count = if codec == Codec::H264 { 2 } else { 3 };
        Self { codec, sets: vec![Vec::new(); count] }
    }

    /// Whether a picture of the stream stands for itself.
    pub fn is_key(&self, data: &[u8]) -> bool {
        let mut parts = kinds(data).map(|first| kind(self.codec, first));
        let first = parts.find(|kind| matches!(kind, Kind::Key | Kind::Picture));
        matches!(first, Some(Kind::Key))
    }

    /// Keeps the parameters that come with a picture, and adds the picture to `out` in the way in which a file has it.
    /// Returns how many bytes that are.
    pub fn repack(&mut self, data: &[u8], out: &mut Blocks) -> Outcome<usize> {
        let before = out.size();
        for unit in units(data) {
            let Some(first) = unit.first() else { continue };
            match kind(self.codec, *first) {
                Kind::Set(place) => self.keep(place, unit)?,
                Kind::Filling => {}
                Kind::Key | Kind::Picture | Kind::Other => {
                    out.add(&(unit.len() as u32).to_be_bytes());
                    out.add(unit);
                }
            }
        }
        Ok(out.size() - before)
    }

    /// They come again with every picture that stands for itself, and they have to stay the same.
    fn keep(&mut self, place: usize, set: &[u8]) -> Outcome<()> {
        let kept = &mut self.sets[place];
        if kept.is_empty() && SENSIBLE.contains(&set.len()) {
            kept.extend(set);
        } else if kept.as_slice() != set {
            return Err(Failure::new("write the movie", "the encoder has changed its parameters"));
        }
        Ok(())
    }

    pub fn are_complete(&self) -> bool {
        self.sets.iter().all(|set| !set.is_empty())
    }

    /// The entry of a file for pictures of this size, once the parameters are complete.
    pub fn entry(&self, (width, height): (u32, u32)) -> Vec<u8> {
        let name = if self.codec == Codec::H264 { b"avc1" } else { b"hvc1" };
        let mut boxes = Boxes::default();
        boxes.add(name, |entry| {
            entry.zeros(6);
            entry.u16s(&[1]);
            entry.zeros(16);
            entry.u16s(&[width as u16, height as u16]);
            // 72 dots per inch, one picture at a time, no name, 24 bits.
            entry.u32s(&[0x48_0000, 0x48_0000, 0]);
            entry.u16s(&[1]);
            entry.zeros(32);
            entry.u16s(&[0x18, 0xffff]);
            match self.codec {
                Codec::H264 => describe_h264(&self.sets[0], &self.sets[1], entry),
                Codec::Hevc => hevc::describe(&self.sets, entry),
            }
            // BT.709 with the limited range of video.
            entry.add(b"colr", |color| {
                color.bytes(b"nclx");
                color.u16s(&[1, 1, 1]);
                color.bytes(&[0]);
            });
        });
        boxes.into_bytes()
    }
}

fn describe_h264(sequence: &[u8], picture: &[u8], boxes: &mut Boxes) {
    boxes.add(b"avcC", |inner| {
        // Profile, compatibility and level come from the stream. Lengths take four bytes, and there is one set of each.
        inner.bytes(&[1, sequence[1], sequence[2], sequence[3], 0xff, 0xe1]);
        inner.u16s(&[sequence.len() as u16]);
        inner.bytes(sequence);
        inner.bytes(&[1]);
        inner.u16s(&[picture.len() as u16]);
        inner.bytes(picture);
        if matches!(sequence[1], 100 | 110 | 122 | 144) {
            // 4:2:0 with 8 bits.
            inner.bytes(&[0xfd, 0xf8, 0xf8, 0]);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEQUENCE: [u8; 5] = [0x67, 100, 0, 51, 0xac];
    const PICTURE: [u8; 4] = [0x68, 0xee, 0x3c, 0x80];

    fn stream(units: &[&[u8]]) -> Vec<u8> {
        units.iter().flat_map(|unit| [&[0, 0, 0, 1][..], *unit].concat()).collect()
    }

    /// What becomes of a picture in the file.
    fn repacked(parameters: &mut Parameters, data: &[u8]) -> Outcome<Vec<u8>> {
        let mut out = Blocks::default();
        let size = parameters.repack(data, &mut out)?;
        assert_eq!(size, out.size());
        Ok(out.parts().flatten().copied().collect())
    }

    #[test]
    fn takes_the_parameters_out_of_h264() {
        let mut parameters = Parameters::new(Codec::H264);
        let key = stream(&[&[9, 16], &SEQUENCE, &PICTURE, &[6, 5, 1], &[0x65, 1, 2, 3], &[12, 255]]);
        assert!(parameters.is_key(&key));
        assert_eq!(repacked(&mut parameters, &key).unwrap(), [0, 0, 0, 3, 6, 5, 1, 0, 0, 0, 4, 0x65, 1, 2, 3]);
        assert!(parameters.are_complete());
        let other = stream(&[&[9, 48], &[0x6e, 64, 1, 7], &[0x41, 7]]);
        assert!(!parameters.is_key(&other));
        assert_eq!(repacked(&mut parameters, &other).unwrap(), [0, 0, 0, 2, 0x41, 7]);
        assert!(repacked(&mut parameters, &stream(&[&[0x67, 66, 0, 51]])).is_err());
    }

    #[test]
    fn describes_h264() {
        let mut parameters = Parameters::new(Codec::H264);
        repacked(&mut parameters, &stream(&[&SEQUENCE, &PICTURE])).unwrap();
        let entry = parameters.entry((1920, 1080));
        assert_eq!(entry[..8], *b"\0\0\0\x89avc1");
        assert_eq!(entry[32..36], [7, 128, 4, 56]);
        let expected =
            b"\0\0\0\x20avcC\x01\x64\0\x33\xff\xe1\0\x05\x67\x64\0\x33\xac\x01\0\x04\x68\xee\x3c\x80\xfd\xf8\xf8\0";
        assert_eq!(entry[86..118], *expected);
        assert_eq!(entry[118..], *b"\0\0\0\x13colrnclx\0\x01\0\x01\0\x01\0");
    }

    #[test]
    fn takes_the_parameters_out_of_hevc() {
        let mut parameters = Parameters::new(Codec::Hevc);
        let sets: [&[u8]; 3] = [&[0x40, 1, 9, 9], &[0x42, 1, 9, 9], &[0x44, 1, 9, 9]];
        let key = stream(&[&[0x46, 1, 80], sets[0], sets[1], sets[2], &[0x26, 1, 5]]);
        assert!(parameters.is_key(&key));
        assert_eq!(repacked(&mut parameters, &key).unwrap(), [0, 0, 0, 3, 0x26, 1, 5]);
        assert!(parameters.are_complete());
        assert!(!parameters.is_key(&stream(&[&[0x02, 1, 5]])));
        assert_eq!(parameters.entry((64, 64))[4..8], *b"hvc1");
    }

    #[test]
    fn nothing_is_made_of_sets_that_are_cut_short() {
        let mut parameters = Parameters::new(Codec::H264);
        assert!(repacked(&mut parameters, &stream(&[&[0x67, 100]])).is_err());
        assert!(!parameters.are_complete());
        assert!(!parameters.is_key(&[]));
    }
}
