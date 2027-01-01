//! What a file says about an HEVC stream.

use super::super::boxes::Boxes;
use super::nal::without_padding;

/// The kind of the first set. The others follow in the same order.
const FIRST: u8 = 32;

/// `sets` are those of the video, the sequence and the pictures.
pub fn describe(sets: &[Vec<u8>], boxes: &mut Boxes) {
    // Behind the header of the unit and one more byte there are the profile, what it is compatible with, its limits,
    // and the level, in the same 12 bytes as here.
    let sequence = without_padding(&sets[1]);
    let mut profile = [0; 12];
    for (target, source) in profile.iter_mut().zip(sequence.iter().skip(3)) {
        *target = *source;
    }
    boxes.add(b"hvcC", |inner| {
        inner.bytes(&[1]);
        inner.bytes(&profile);
        // Nothing about slices and threads, 4:2:0 with 8 bits, no fixed rate, one layer, and lengths of four bytes.
        inner.bytes(&[0xf0, 0, 0xfc, 0xfd, 0xf8, 0xf8, 0, 0, 0x0f, sets.len() as u8]);
        for (kind, set) in (FIRST..).zip(sets) {
            inner.bytes(&[0x80 | kind]);
            inner.u16s(&[1, set.len() as u16]);
            inner.bytes(set);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copies_profile_and_level() {
        // Main profile, level 5.1, with a byte in between that only prevents a start code.
        let sequence = [0x42, 1, 1, 0x01, 0x60, 0, 0, 3, 0, 0x90, 0, 0, 3, 0, 0, 3, 0, 153, 0xa0];
        let sets = [vec![0x40, 1], sequence.to_vec(), vec![0x44, 1]];
        let mut boxes = Boxes::default();
        describe(&sets, &mut boxes);
        let bytes = boxes.into_bytes();
        assert_eq!(bytes[8..21], [1, 0x01, 0x60, 0, 0, 0, 0x90, 0, 0, 0, 0, 0, 153]);
        assert_eq!(bytes[21..31], [0xf0, 0, 0xfc, 0xfd, 0xf8, 0xf8, 0, 0, 0x0f, 3]);
        assert_eq!(bytes[31..38], [0xa0, 0, 1, 0, 2, 0x40, 1]);
    }
}
