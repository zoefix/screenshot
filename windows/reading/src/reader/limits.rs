//! How large a picture may be. Whatever is larger comes neither from a screen nor from a long image.

use std::ops::RangeInclusive;

/// In pixels.
pub const LONGEST_SIDE: u32 = 65_500;

/// 800 MB in memory.
pub const MOST_PIXELS: u64 = 200_000_000;

/// Pixels per point.
pub const SCALES: RangeInclusive<f64> = 0.1..=16.0;

/// The bytes of a picture of this size, or nothing when it is empty or too large.
pub fn length(width: u32, height: u32) -> Option<usize> {
    let (sides, pixels) = (1..=LONGEST_SIDE, u64::from(width) * u64::from(height));
    let fits = sides.contains(&width) && sides.contains(&height) && pixels <= MOST_PIXELS;
    fits.then(|| pixels as usize * 4)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_what_cannot_be_a_picture() {
        assert_eq!(length(3840, 2160), Some(33_177_600));
        assert_eq!(length(3000, 65_500), Some(786_000_000));
        for (width, height) in [(0, 9), (9, 0), (65_501, 1), (20_000, 20_000), (u32::MAX, u32::MAX)] {
            assert_eq!(length(width, height), None, "{width} x {height}");
        }
    }
}
