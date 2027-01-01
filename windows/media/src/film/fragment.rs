//! What a piece of a movie says about itself, so that it can be shown without anything that comes after it.

use super::boxes::Boxes;
use super::piece::{Part, Piece, Sample};

/// Says that places count from the beginning of the piece.
const FROM_HERE: u32 = 0x02_0000;
/// Says that there is a place for the data, and that every sample has its duration, its size and its kind.
pub const SAYS_ALL: u32 = 0x701;
/// The kind of a picture that needs no other one, and of one that does.
pub const KEY: u32 = 0x0200_0000;
const OTHER: u32 = 0x0101_0000;

/// Everything that comes before the data of a piece, which follow in the order of the tracks. `number` counts from 1.
pub fn head(number: u32, piece: &Piece) -> Vec<u8> {
    // Where the data are counts from the beginning of the box that is only finished when it says so.
    let size = describe(number, piece, 0).len() as u32;
    let mut head = describe(number, piece, size + 8);
    head.extend((piece.size() as u32 + 8).to_be_bytes());
    head.extend(b"mdat");
    head
}

fn describe(number: u32, piece: &Piece, mut place: u32) -> Vec<u8> {
    let mut boxes = Boxes::default();
    boxes.add(b"moof", |fragment| {
        fragment.add_full(b"mfhd", 0, 0, |header| header.u32s(&[number]));
        for (track, part) in (1..).zip(&piece.parts) {
            if !part.samples.is_empty() {
                fragment.add(b"traf", |inner| describe_part(track, part, place, inner));
            }
            place += part.data.size() as u32;
        }
    });
    boxes.into_bytes()
}

fn describe_part(track: u32, part: &Part, place: u32, boxes: &mut Boxes) {
    boxes.add_full(b"tfhd", 0, FROM_HERE, |header| header.u32s(&[track]));
    boxes.add_full(b"tfdt", 1, 0, |time| time.u64s(&[part.start]));
    boxes.add_full(b"trun", 0, SAYS_ALL, |run| {
        run.u32s(&[part.samples.len() as u32, place]);
        for Sample { duration, size, is_key } in part.samples.iter().copied() {
            run.u32s(&[duration, size, if is_key { KEY } else { OTHER }]);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::film::piece::Blocks;

    fn part(start: u64, samples: &[(u32, u32, bool)]) -> Part {
        let samples = samples.iter().map(|&(duration, size, is_key)| Sample { duration, size, is_key });
        let samples: Vec<Sample> = samples.collect();
        let mut data = Blocks::default();
        samples.iter().for_each(|sample| data.add(&vec![7; sample.size as usize]));
        Part { start, samples, data }
    }

    #[test]
    fn a_piece_says_what_is_in_it() {
        let pictures = part(90_000, &[(1500, 3, true), (1501, 2, false)]);
        let piece = Piece { entry: None, parts: vec![pictures, part(0, &[]), part(48_000, &[(1024, 4, true)])] };
        let expected = b"\0\0\0\xbcmoof\0\0\0\x10mfhd\0\0\0\0\0\0\0\x02\
            \0\0\0\x58traf\0\0\0\x10tfhd\0\x02\0\0\0\0\0\x01\0\0\0\x14tfdt\x01\0\0\0\0\0\0\0\0\x01\x5f\x90\
            \0\0\0\x2ctrun\0\0\x07\x01\0\0\0\x02\0\0\0\xc4\0\0\x05\xdc\0\0\0\x03\x02\0\0\0\
            \0\0\x05\xdd\0\0\0\x02\x01\x01\0\0\
            \0\0\0\x4ctraf\0\0\0\x10tfhd\0\x02\0\0\0\0\0\x03\0\0\0\x14tfdt\x01\0\0\0\0\0\0\0\0\0\xbb\x80\
            \0\0\0\x20trun\0\0\x07\x01\0\0\0\x01\0\0\0\xc9\0\0\x04\0\0\0\0\x04\x02\0\0\0\
            \0\0\0\x11mdat";
        assert_eq!(head(2, &piece), expected);
    }
}
