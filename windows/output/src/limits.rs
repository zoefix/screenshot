//! How large an image may be. Whatever is larger did not come from a screen.

/// In pixels.
pub const LONGEST_SIDE: u32 = 32_768;

/// 1 GB in memory. Photos of 200 million pixels, the largest that phones take, still fit, and so does the largest
/// square that a ratio can ask for on a screen with two pixels per point.
pub const MOST_PIXELS: u64 = 1 << 28;

/// Of a file with a picture, in bytes.
pub const LARGEST_FILE: u64 = 1 << 28;

/// Pixels per point. No screen is set to more than 500 %.
pub const SCALES: std::ops::RangeInclusive<f64> = 0.1..=16.0;

/// The bytes of an image of this size, or nothing when it is empty or too large.
pub fn length(width: u32, height: u32) -> Option<usize> {
    let (sides, pixels) = (1..=LONGEST_SIDE, u64::from(width) * u64::from(height));
    let fits = sides.contains(&width) && sides.contains(&height) && pixels <= MOST_PIXELS;
    fits.then(|| pixels as usize * 4)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_what_no_screen_can_be() {
        assert_eq!(length(3840, 2160), Some(33_177_600));
        assert_eq!(length(16_382, 16_382), Some(16_382 * 16_382 * 4));
        assert_eq!(length(16_320, 12_240), Some(16_320 * 12_240 * 4));
        for (width, height) in [(0, 9), (9, 0), (32_769, 1), (1, 32_769), (32_768, 8_193), (u32::MAX, u32::MAX)] {
            assert_eq!(length(width, height), None, "{width} x {height}");
        }
    }
}
