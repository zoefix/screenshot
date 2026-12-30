//! Colors the way people see them.

use std::array;
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};
use std::sync::LazyLock;

use screenshot_image::Pixel;

use crate::alpha::straighten;

/// Red, green and blue in sRGB.
pub(in crate::animation) type Rgb = [u8; 3];

/// Lightness, green to red, and blue to yellow in Oklab, where equal distances look about equally large. In whole
/// numbers, so that every processor comes to the same result: `UNITS` from black to white, 6 to 9 for a level of grey.
pub(super) type Lab = [i32; 3];

pub(super) const UNITS: f64 = 2048.0;

/// Undoes the transfer curve of sRGB.
static LINEAR: LazyLock<[f64; 256]> = LazyLock::new(|| {
    array::from_fn(|level| {
        let value = level as f64 / 255.0;
        if value <= 0.04045 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) }
    })
});

/// With the matrices of CSS Color 4.
pub(super) fn lab(color: Rgb) -> Lab {
    let [red, green, blue] = color.map(|channel| LINEAR[usize::from(channel)]);
    let long = cube_root(0.4122214708 * red + 0.5363325363 * green + 0.0514459929 * blue);
    let medium = cube_root(0.2119034982 * red + 0.6806995451 * green + 0.1073969566 * blue);
    let short = cube_root(0.0883024619 * red + 0.2817188376 * green + 0.6299787005 * blue);
    let lightness = 0.2104542553 * long + 0.7936177850 * medium - 0.0040720468 * short;
    let a = 1.9779984951 * long - 2.4285922050 * medium + 0.4505937099 * short;
    let b = 0.0259040371 * long + 0.7827717662 * medium - 0.8086757660 * short;
    [lightness, a, b].map(|value| (value * UNITS).round() as i32)
}

/// To about six digits, and several times faster than the exact one.
fn cube_root(value: f64) -> f64 {
    // Dividing the exponent by three comes close, and each of Newton's steps doubles the number of correct digits.
    let guess = f64::from(f32::from_bits((value as f32).to_bits() / 3 + 0x2A51_19F2));
    let guess = (2.0 * guess + value / (guess * guess)) / 3.0;
    (2.0 * guess + value / (guess * guess)) / 3.0
}

/// The square of the distance between two colors.
pub(super) fn distance(a: Lab, b: Lab) -> u32 {
    a.iter().zip(b).map(|(a, b)| (a - b).pow(2) as u32).sum()
}

/// A GIF knows nothing between opaque and not there at all.
pub(in crate::animation) fn is_visible(pixel: Pixel) -> bool {
    pixel[3] >= 128
}

pub(super) fn visible_color(pixel: Pixel) -> Option<Rgb> {
    let [blue, green, red, _] = straighten(pixel);
    is_visible(pixel).then_some([red, green, blue])
}

/// A color as a single number.
pub(super) fn pack([red, green, blue]: Rgb) -> u32 {
    u32::from_be_bytes([0, red, green, blue])
}

/// A table with packed colors as keys.
pub(super) type ColorMap<V> = HashMap<u32, V, BuildHasherDefault<ColorHasher>>;

/// Faster than the usual hash, which protects from keys that are chosen to collide. Here they are pixels of the user.
#[derive(Default)]
pub(super) struct ColorHasher(u64);

impl Hasher for ColorHasher {
    fn write(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.write_u32(u32::from(byte));
        }
    }

    fn write_u32(&mut self, value: u32) {
        let product = (self.0 ^ u64::from(value)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        self.0 = product ^ (product >> 32);
    }

    fn finish(&self) -> u64 {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How far apart two colors look, where 1 is the distance between black and white.
    fn apart(a: Rgb, b: Rgb) -> f64 {
        f64::from(distance(lab(a), lab(b))).sqrt() / UNITS
    }

    #[test]
    fn agrees_with_css() {
        // oklch(62.8% 0.258 29.2), oklch(86.6% 0.295 142.5), oklch(45.2% 0.313 264.1)
        for (color, lightness, chroma, hue) in
            [([255, 0, 0], 0.628, 0.258, 29.2), ([0, 255, 0], 0.866, 0.295, 142.5), ([0, 0, 255], 0.452, 0.313, 264.1)]
        {
            let [l, a, b] = lab(color).map(|value| f64::from(value) / UNITS);
            assert!((l - lightness).abs() < 0.002, "{color:?}: {l}");
            assert!((a.hypot(b) - chroma).abs() < 0.002, "{color:?}: {a}, {b}");
            assert!((b.atan2(a).to_degrees().rem_euclid(360.0) - hue).abs() < 0.3, "{color:?}: {a}, {b}");
        }
        assert_eq!(lab([0; 3]), [0; 3]);
        assert_eq!(lab([255; 3]), [2048, 0, 0]);
    }

    #[test]
    fn takes_cube_roots() {
        for step in 0..=1000 {
            let value = f64::from(step) / 1000.0;
            assert!((cube_root(value) - value.cbrt()).abs() < 1e-5, "{value}");
        }
    }

    #[test]
    fn a_level_of_grey_is_a_small_step() {
        for level in [60, 128, 200, 250] {
            let step = apart([level; 3], [level + 1; 3]);
            assert!((0.002..0.005).contains(&step), "{level}: {step}");
        }
        assert!(apart([255, 0, 0], [0, 255, 0]) > 0.5);
    }

    #[test]
    fn pixels_are_there_or_not() {
        assert_eq!(visible_color([1, 2, 3, 255]), Some([3, 2, 1]));
        assert_eq!(visible_color([64, 32, 0, 128]), Some([0, 64, 128]));
        assert_eq!(visible_color([64, 32, 0, 127]), None);
        assert_eq!(visible_color([0; 4]), None);
    }
}
