//! Sounds as they are, in files that everybody can edit: RIFF with 16 bits for each side.

use super::{Moment, RATE};

/// Bytes before the sound.
pub const HEADER: usize = 44;

/// Bytes in each moment.
const WIDTH: u32 = 4;

/// The bytes of a file with so many moments. Nothing when no such file can hold them, because it counts with 32 bits.
pub fn length(moments: u64) -> Option<u32> {
    moments.checked_mul(WIDTH.into())?.checked_add(HEADER as u64)?.try_into().ok()
}

/// What comes before the sound. Nothing when that is too long.
pub fn header(moments: u64) -> Option<[u8; HEADER]> {
    let length = length(moments)?;
    let parts: [&[u8]; 13] = [
        b"RIFF",
        &(length - 8).to_le_bytes(),
        b"WAVE",
        b"fmt ",
        &16_u32.to_le_bytes(),
        // Plain numbers, left and right.
        &1_u16.to_le_bytes(),
        &2_u16.to_le_bytes(),
        &RATE.to_le_bytes(),
        &(RATE * WIDTH).to_le_bytes(),
        &(WIDTH as u16).to_le_bytes(),
        &16_u16.to_le_bytes(),
        b"data",
        &(length - HEADER as u32).to_le_bytes(),
    ];
    parts.concat().try_into().ok()
}

pub fn write(sound: &[Moment], bytes: &mut Vec<u8>) {
    let number = |level: f32| (level.clamp(-1.0, 1.0) * f32::from(i16::MAX)).round() as i16;
    bytes.extend(sound.iter().flatten().flat_map(|level| number(*level).to_le_bytes()));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_header_says_what_follows() {
        let header = header(2).unwrap();
        let number = |at: usize| u32::from_le_bytes(header[at..at + 4].try_into().unwrap());
        assert_eq!((&header[..4], &header[8..16], &header[36..40]), (&b"RIFF"[..], &b"WAVEfmt "[..], &b"data"[..]));
        // Without the first eight bytes, and without all of them.
        assert_eq!((number(4), number(16), number(40)), (44, 16, 8));
        // Plain, two sides, then how many of them in a second, and with how many bytes and bits.
        assert_eq!((number(20), number(24), number(28), number(32)), (0x2_0001, 48_000, 192_000, 0x10_0004));
        assert_eq!(length(2), Some(52));
    }

    #[test]
    fn there_is_a_limit() {
        let most = u64::from((u32::MAX - 44) / 4);
        assert!(header(most).is_some() && header(most + 1).is_none());
        assert!(header(u64::MAX).is_none() && header(u64::MAX / 4).is_none());
    }

    #[test]
    fn levels_become_numbers() {
        let mut bytes = Vec::new();
        write(&[[0.0, 1.0], [-1.0, 7.0], [0.5, f32::NAN]], &mut bytes);
        let numbers: Vec<i16> = bytes.as_chunks::<2>().0.iter().map(|number| i16::from_le_bytes(*number)).collect();
        assert_eq!(numbers, [0, 32_767, -32_767, 32_767, 16_384, 0]);
    }
}
