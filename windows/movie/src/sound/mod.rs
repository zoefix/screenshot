//! Sounds on their way from the tracks of a movie into a single one: put together without gaps, mixed, and as fast as
//! the pictures.

mod line;
mod mix;
mod stretch;
pub mod wav;

pub use self::line::Line;
pub use self::mix::{Mix, Track, audible};

use crate::span::SECOND;

/// Left and right, from -1 to 1.
pub type Moment = [f32; 2];

/// Moments in each second.
pub const RATE: u32 = 48_000;

/// Of a sound that is compressed.
pub const BIT_RATE: u32 = 160_000;

/// How many moments there are in this time.
pub fn moments(time: i64) -> i64 {
    (time * i64::from(RATE) + SECOND / 2).div_euclid(SECOND)
}

pub fn time(moments: i64) -> i64 {
    (moments * SECOND + i64::from(RATE) / 2).div_euclid(RATE.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_and_moments_belong_together() {
        assert_eq!((moments(SECOND), time(48_000)), (48_000, SECOND));
        assert_eq!((moments(-SECOND), moments(0)), (-48_000, 0));
        for moment in [0, 1, 2, 3, 1023, 1024, 172_800_001] {
            assert_eq!(moments(time(moment)), moment);
        }
    }
}
