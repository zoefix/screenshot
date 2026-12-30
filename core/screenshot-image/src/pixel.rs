//! Arithmetic on single pixels. Channels have 8 bits, and 255 stands for one.

/// Blue, green, red and alpha, the colors premultiplied.
pub type Pixel = [u8; 4];

/// `a × b`, rounded to the nearest value.
#[inline(always)]
pub(crate) fn multiply(a: u8, b: u8) -> u8 {
    let product = u16::from(a) * u16::from(b) + 128;
    ((product + (product >> 8)) >> 8) as u8
}

#[inline(always)]
pub(crate) fn fade(pixel: Pixel, strength: u8) -> Pixel {
    pixel.map(|channel| multiply(channel, strength))
}

/// `above` and whatever it lets through of `below`.
#[inline(always)]
pub(crate) fn over(above: Pixel, below: Pixel) -> Pixel {
    let below = fade(below, u8::MAX - above[3]);
    std::array::from_fn(|channel| above[channel].saturating_add(below[channel]))
}

/// The largest difference in any channel.
#[inline(always)]
pub(crate) fn difference(a: Pixel, b: Pixel) -> u8 {
    a[0].abs_diff(b[0]).max(a[1].abs_diff(b[1])).max(a[2].abs_diff(b[2])).max(a[3].abs_diff(b[3]))
}

pub(crate) fn is_opaque(pixels: &[Pixel]) -> bool {
    let all = pixels.iter().fold(u32::MAX, |all, pixel| all & u32::from_ne_bytes(*pixel));
    all.to_ne_bytes()[3] == u8::MAX
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multiplies_with_exact_rounding() {
        for a in 0..=u8::MAX {
            for b in 0..=u8::MAX {
                let exact = (u32::from(a) * u32::from(b) + 127) / 255;
                assert_eq!(u32::from(multiply(a, b)), exact, "{a} × {b}");
            }
        }
    }

    #[test]
    fn lays_one_pixel_over_another() {
        assert_eq!(over([1, 2, 3, 255], [9, 9, 9, 255]), [1, 2, 3, 255]);
        assert_eq!(over([0; 4], [9, 8, 7, 200]), [9, 8, 7, 200]);
        assert_eq!(over([0, 0, 0, 128], [255; 4]), [127, 127, 127, 255]);
        // Not premultiplied: wrong, but no reason to wrap around.
        assert_eq!(over([255, 255, 255, 0], [255; 4]), [255; 4]);
    }

    #[test]
    fn the_channel_that_differs_most_counts() {
        assert_eq!(difference([9, 9, 9, 255], [9, 9, 9, 255]), 0);
        for channel in 0..4 {
            let mut other = [101, 102, 103, 104];
            other[channel] = 70;
            assert_eq!(difference([100; 4], other), 30);
            assert_eq!(difference(other, [100; 4]), 30);
        }
    }

    #[test]
    fn one_translucent_pixel_is_enough() {
        assert!(is_opaque(&[]));
        assert!(is_opaque(&[[0, 0, 0, 255]; 9]));
        let mut pixels = [[7, 7, 7, 255]; 9];
        pixels[5][3] = 254;
        assert!(!is_opaque(&pixels));
    }
}
