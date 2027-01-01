//! What lies over an image while its text is lit: everything gets dark but the text.

use std::ops::Range;

use screenshot_reading::Light;

use crate::geometry::Size;

/// How dark it gets, from 0 to 255.
const DARKNESS: f32 = 128.0;
/// The edges of the light are soft anyway, and more pixels than this would only take up memory.
const MOST_PIXELS: f32 = 1_000_000.0;

/// A rectangle with round corners, in the pixels of the result.
struct Shape {
    middle: (f32, f32),
    half: (f32, f32),
    radius: f32,
}

impl Shape {
    fn of(light: &Light, (across, down): (f32, f32)) -> Self {
        let half = (light.area.width * across / 2.0, light.area.height * down / 2.0);
        let middle = (light.area.x * across + half.0, light.area.y * down + half.1);
        Self { middle, half, radius: (light.radius * across.min(down)).min(half.0).min(half.1) }
    }

    /// How much of a pixel it covers, from 0 to 1.
    fn share(&self, x: usize, y: usize) -> f32 {
        let beyond = |at: usize, middle: f32, half: f32| (at as f32 + 0.5 - middle).abs() - (half - self.radius);
        let (across, down) = (beyond(x, self.middle.0, self.half.0), beyond(y, self.middle.1, self.half.1));
        let distance = across.max(down).min(0.0) + across.max(0.0).hypot(down.max(0.0)) - self.radius;
        (0.5 - distance).clamp(0.0, 1.0)
    }
}

/// The pixels that something between two places touches.
fn touched(middle: f32, half: f32, length: usize) -> Range<usize> {
    ((middle - half).floor().max(0.0) as usize).min(length)..((middle + half).ceil().max(0.0) as usize).min(length)
}

/// Black with holes, as BGRA, premultiplied, for an image of so many pixels. A large image gets fewer of them, which
/// have to be stretched.
pub fn dark((width, height): (u32, u32), lights: &[Light]) -> (Vec<u8>, Size) {
    let (width, height) = (width.max(1) as f32, height.max(1) as f32);
    let factor = (MOST_PIXELS / (width * height)).sqrt().min(1.0);
    let side = |length: f32| ((length * factor).round() as usize).max(1);
    let (wide, high) = (side(width), side(height));
    let mut pixels = vec![[0, 0, 0, DARKNESS as u8]; wide * high];
    for light in lights {
        let shape = Shape::of(light, (wide as f32 / width, high as f32 / height));
        for y in touched(shape.middle.1, shape.half.1, high) {
            for x in touched(shape.middle.0, shape.half.0, wide) {
                let alpha = &mut pixels[y * wide + x][3];
                *alpha = (*alpha).min((DARKNESS * (1.0 - shape.share(x, y))).round() as u8);
            }
        }
    }
    (pixels.into_flattened(), Size { width: wide as i32, height: high as i32 })
}

#[cfg(test)]
mod tests {
    use screenshot_reading::Area;

    use super::*;

    fn light(x: f32, y: f32, width: f32, height: f32) -> Light {
        Light { area: Area { x, y, width, height }, radius: 4.0 }
    }

    /// How dark a pixel is.
    fn at((pixels, size): &(Vec<u8>, Size), x: i32, y: i32) -> u8 {
        pixels[((y * size.width + x) * 4 + 3) as usize]
    }

    #[test]
    fn everything_but_the_text_gets_dark() {
        let dark = dark((100, 60), &[light(20.0, 10.0, 40.0, 20.0), light(70.0, 40.0, 30.0, 20.0)]);
        assert_eq!((dark.1, dark.0.len()), (Size { width: 100, height: 60 }, 24_000));
        for (x, y) in [(0, 0), (19, 20), (60, 20), (40, 9), (40, 30), (65, 50)] {
            assert_eq!(at(&dark, x, y), 128, "{x}, {y}");
        }
        for (x, y) in [(40, 20), (20, 20), (59, 20), (40, 10), (40, 29), (99, 50)] {
            assert_eq!(at(&dark, x, y), 0, "{x}, {y}");
        }
        // The corners are round and soft.
        assert!(at(&dark, 20, 10) > 64 && (1..128).contains(&at(&dark, 21, 11)));
        assert!(dark.0.chunks_exact(4).all(|pixel| pixel[..3] == [0, 0, 0]));
    }

    #[test]
    fn a_large_image_gets_fewer_pixels() {
        let dark = dark((4000, 2000), &[light(1000.0, 500.0, 2000.0, 1000.0)]);
        assert!(dark.0.len() <= 4_010_000 && dark.1.width == 2 * dark.1.height, "{:?}", dark.1);
        let (x, y) = (dark.1.width / 2, dark.1.height / 2);
        assert_eq!((at(&dark, x, y), at(&dark, x / 4, y)), (0, 128));
        assert_eq!((at(&dark, x / 2 - 2, y), at(&dark, x / 2 + 2, y)), (128, 0));
    }

    #[test]
    fn what_makes_no_sense_changes_nothing() {
        let strange =
            [light(f32::NAN, 0.0, 10.0, 10.0), light(-50.0, -50.0, 20.0, 20.0), light(500.0, 5.0, 10.0, 10.0)];
        let dark = dark((20, 20), &strange);
        assert!(dark.0.chunks_exact(4).all(|pixel| pixel[3] == 128));
        assert_eq!(super::dark((0, 0), &[]).1, Size { width: 1, height: 1 });
    }
}
