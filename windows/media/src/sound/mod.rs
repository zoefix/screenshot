//! The sounds of a movie.

#[cfg(windows)]
mod aac;
#[cfg(windows)]
mod voice;

#[cfg(windows)]
pub use aac::Aac;
#[cfg(windows)]
pub use voice::Voice;

use crate::plan::Moment;

/// What the encoder of the system knows, in bits per second.
const BIT_RATES: [u32; 4] = [96_000, 128_000, 160_000, 192_000];

/// The encoder keeps two stretches to itself, and lets go of them only if they are full. So there is always more than
/// that, in moments.
pub const LEAST: usize = 3 * 1024;

/// What the encoder puts in front of a sound, in moments. That of the system begins with the first one, which it fades
/// in for a fiftieth of a second instead.
pub const LEAD: u32 = 0;

pub fn nearest_bit_rate(wanted: u32) -> u32 {
    BIT_RATES.into_iter().min_by_key(|rate| rate.abs_diff(wanted)).unwrap_or(wanted)
}

/// Numbers with 16 bits, the only ones that the encoder of the system takes.
pub fn whole_numbers(sound: &[Moment], bytes: &mut [u8]) {
    for (target, value) in bytes.as_chunks_mut::<2>().0.iter_mut().zip(sound.iter().flatten()) {
        // What is no number at all becomes silence.
        *target = ((value.clamp(-1.0, 1.0) * 32_767.0).round() as i16).to_le_bytes();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_become_whole_numbers() {
        let mut bytes = [9; 12];
        whole_numbers(&[[0.0, 1.0], [-1.0, -2.0], [f32::NAN, 0.5]], &mut bytes);
        assert_eq!(bytes, [0, 0, 0xff, 0x7f, 0x01, 0x80, 0x01, 0x80, 0, 0, 0, 0x40]);
    }

    #[test]
    fn there_are_only_a_few_bit_rates() {
        let rates = [0, 100_000, 160_000, 1_000_000].map(nearest_bit_rate);
        assert_eq!(rates, [96_000, 96_000, 160_000, 192_000]);
    }
}
