//! How large an image may be. Whatever is larger did not come from a screen.

/// In pixels. No screen is as large as that, but a long image can have 60,000 of them, and whatever its look adds.
pub const LONGEST_SIDE: u32 = 1 << 17;

/// 1 GB in memory. Photos of 200 million pixels, the largest that phones take, still fit, and so does the largest
/// square that a ratio can ask for on a screen with two pixels per point.
pub const MOST_PIXELS: u64 = 1 << 28;

/// Of a file with a picture, in bytes.
pub const LARGEST_FILE: u64 = 1 << 28;

/// The largest screens have 7680 pixels across, and there may be a backdrop around them.
const LONGEST_SCREEN: u32 = 10_000;

/// Of a bitmap that is longer than that, in pixels: half of a screen with 4K, ten times as long.
const LARGEST_BITMAP: u64 = 1 << 25;

/// Pixels per point. No screen is set to more than 500 %.
pub const SCALES: std::ops::RangeInclusive<f64> = 0.1..=16.0;

/// The bytes of an image of this size, or nothing when it is empty or too large.
pub fn length(width: u32, height: u32) -> Option<usize> {
    let (sides, pixels) = (1..=LONGEST_SIDE, u64::from(width) * u64::from(height));
    let fits = sides.contains(&width) && sides.contains(&height) && pixels <= MOST_PIXELS;
    fits.then(|| pixels as usize * 4)
}

/// Whether a finished image can be as large, if it never has to be in memory as a whole.
pub fn is_image(width: u32, height: u32) -> bool {
    let sides = 1..=LONGEST_SIDE;
    sides.contains(&width) && sides.contains(&height)
}

/// Whether the clipboard gets a bitmap of an image as well. Whoever pastes a very long one has to know PNG: nobody
/// wants to lose that much memory.
pub fn has_bitmap(width: u32, height: u32) -> bool {
    width.max(height) <= LONGEST_SCREEN || u64::from(width) * u64::from(height) <= LARGEST_BITMAP
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_what_no_screen_can_be() {
        assert_eq!(length(3840, 2160), Some(33_177_600));
        assert_eq!(length(16_382, 16_382), Some(16_382 * 16_382 * 4));
        assert_eq!(length(16_320, 12_240), Some(16_320 * 12_240 * 4));
        for (width, height) in [(0, 9), (9, 0), (131_073, 1), (1, 131_073), (32_768, 8_193), (u32::MAX, u32::MAX)] {
            assert_eq!(length(width, height), None, "{width} x {height}");
        }
    }

    #[test]
    fn a_long_image_may_be_larger() {
        assert_eq!(length(1200, 60_000), Some(288_000_000));
        // Too much for the memory, but not for a file.
        assert!(length(5120, 60_000).is_none() && is_image(5120, 60_000));
        assert!(!is_image(0, 9) && !is_image(9, 1 << 18));
    }

    #[test]
    fn every_screen_fits_on_the_clipboard() {
        assert!(has_bitmap(7680, 4320) && has_bitmap(8016, 8016) && has_bitmap(1300, 25_000));
        assert!(!has_bitmap(2600, 25_000) && !has_bitmap(1300, 60_000));
    }
}
