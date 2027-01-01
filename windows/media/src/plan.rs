//! What a movie is to be like, and what has become of it.

use screenshot_recording::Codec;

use crate::failure::{Failure, Outcome};

/// Both sides of a sound at one moment: left and right.
pub type Moment = [f32; 2];

/// So many moments are in a second of every sound. The system converts whatever is different.
pub const RATE: u32 = 48_000;

/// Of a sound in a movie, in bits per second.
pub const SOUND_BITS: u32 = 160_000;

/// From one picture that stands for itself to the next. A movie can be cut there without writing it anew.
pub const SECONDS_BETWEEN_KEYS: u32 = 2;

/// More than anybody can hear apart.
const MOST_SOUNDS: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub codec: Codec,
    /// Of the pictures that come in, in pixels.
    pub source: (u32, u32),
    /// Of the movie. Even numbers.
    pub size: (u32, u32),
    /// Pictures in each second, at most.
    pub rate: u32,
    /// Bits per second at most. Nothing for what a movie full of movement needs to look good.
    pub bit_rate: Option<u32>,
    /// How many tracks with sounds there are.
    pub sounds: usize,
}

impl Plan {
    /// Whether an encoder could do what it asks for. Plans come from other processes.
    pub(crate) fn check(&self) -> Outcome<()> {
        let is_side = |side: u32| (2..=16_384).contains(&side);
        let is_sensible = is_side(self.source.0)
            && is_side(self.source.1)
            && is_side(self.size.0)
            && is_side(self.size.1)
            && self.size.0.is_multiple_of(2)
            && self.size.1.is_multiple_of(2)
            && (1..=240).contains(&self.rate)
            && self.sounds <= MOST_SOUNDS;
        if is_sensible { Ok(()) } else { Err(Failure::new("plan a movie", "there is no such movie")) }
    }
}

/// A file that is finished.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Written {
    pub bytes: u64,
    pub pictures: u64,
    pub seconds: f64,
}

/// What a movie full of movement needs to look good, in bits per second. The same as in the app for the Mac.
pub fn bit_rate(codec: Codec, size: (u32, u32), rate: u32) -> u32 {
    let pixels = f64::from(size.0) * f64::from(size.1) * f64::from(rate);
    let bits = if codec == Codec::H264 { 0.14 } else { 0.09 };
    // Twice the pictures do not need twice the bits, because they are more alike.
    (pixels * bits * (30.0 / f64::from(rate.max(30))).sqrt()).clamp(1e6, 80e6) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bit_rates_follow_from_size_and_rate() {
        assert_eq!(bit_rate(Codec::H264, (1920, 1080), 30), 8_709_120);
        assert_eq!(bit_rate(Codec::Hevc, (5120, 2880), 60) / 100_000, 563);
        assert_eq!(bit_rate(Codec::H264, (64, 64), 10), 1_000_000);
        assert_eq!(bit_rate(Codec::H264, (7680, 4320), 120), 80_000_000);
    }

    #[test]
    fn nonsense_is_no_plan() {
        let plan = Plan { codec: Codec::H264, source: (101, 51), size: (100, 50), rate: 60, bit_rate: None, sounds: 2 };
        assert!(plan.check().is_ok());
        assert!(Plan { size: (101, 50), ..plan.clone() }.check().is_err());
        assert!(Plan { source: (0, 50), ..plan.clone() }.check().is_err());
        assert!(Plan { rate: 0, ..plan.clone() }.check().is_err());
        assert!(Plan { sounds: 9, ..plan }.check().is_err());
    }
}
