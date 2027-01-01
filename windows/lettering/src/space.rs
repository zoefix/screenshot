//! Looks for icons, borders and switches beside a text and below it. A longer translation must not run into them, and
//! nobody but the pixels knows about them.

use screenshot_image::{Image, Pixel};

use crate::frame::Part;

/// Neighbors that differ by more levels than this do not belong to the same background.
const SMOOTH: u8 = 14;
/// So many lines of pixels tell on each side what the background is like.
const SAMPLE: usize = 4;
/// Soft edges of letters end within this distance, and something stays free in front of whatever is there. In points.
const EDGE: f64 = 1.5;
const GAP: f64 = 4.0;

/// Around a text as far as there is nothing but background, on the left, on the right and below. Looks no further than
/// `limits`. All places are in pixels of the picture.
pub(crate) fn clearing(image: &Image<'_>, text: Part, limits: Part, scale: f64) -> Part {
    let whole = Part::new(0, 0, image.width() as i32, image.height() as i32);
    if text.is_empty() || text != text.shared_with(whole) {
        return limits;
    }
    let (edge, gap) = ((EDGE * scale).ceil() as i32, (GAP * scale).round() as i32);
    let far = limits.shared_with(whole);
    let differs = |x: i32, y: i32, other_x: i32, other_y: i32| {
        let pixel = |x: i32, y: i32| image.row(y as usize)[x as usize];
        is_different(pixel(x, y), pixel(other_x, other_y))
    };
    let ends_before = |x: &i32| (text.top..text.bottom).any(|y| differs(*x, y, x + 1, y));
    let ends_after = |x: &i32| (text.top..text.bottom).any(|y| differs(*x, y, x - 1, y));
    let ends_below = |y: &i32| (text.left..text.right).any(|x| differs(x, *y, x, y - 1));
    let (before, after) = ((far.left..=text.left - edge).rev(), text.right + edge..far.right);
    let below = text.bottom + edge..far.bottom;

    // On a photo there are borders everywhere, so they mean nothing.
    let restless = before.clone().take(SAMPLE).filter(ends_before).count()
        + after.clone().take(SAMPLE).filter(ends_after).count()
        + below.clone().take(SAMPLE).filter(ends_below).count();
    if restless >= 3 * SAMPLE / 2 {
        return limits;
    }
    let (mut before, mut after, mut below) = (before, after, below);
    let left = before.find(ends_before).map_or(far.left, |x| x + 1 + gap);
    let right = after.find(ends_after).map_or(far.right, |x| x - gap);
    let bottom = below.find(ends_below).map_or(far.bottom, |y| y - gap);
    Part { left: left.min(text.left), top: text.top, right: right.max(text.right), bottom: bottom.max(text.bottom) }
}

fn is_different(one: Pixel, other: Pixel) -> bool {
    one != other && one.iter().zip(&other).take(3).any(|(one, other)| one.abs_diff(*other) > SMOOTH)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: i32 = 300;
    const HEIGHT: i32 = 100;

    /// In a picture with these colors, `0xRRGGBB`.
    fn found(color: impl Fn(i32, i32) -> u32) -> Part {
        let places = (0..HEIGHT).flat_map(|y| (0..WIDTH).map(move |x| (x, y)));
        let pixels: Vec<Pixel> = places.map(|(x, y)| (color(x, y) | 0xFF00_0000).to_le_bytes()).collect();
        let image = Image::new(pixels.as_flattened(), WIDTH as usize, HEIGHT as usize, WIDTH as usize * 4).unwrap();
        clearing(&image, Part::new(40, 20, 40, 16), Part::new(0, 0, WIDTH, HEIGHT), 2.0)
    }

    #[test]
    fn an_icon_is_in_the_way() {
        let icon = |x: i32, y: i32| (180..200).contains(&x) && (24..34).contains(&y);
        assert_eq!(found(|x, y| if icon(x, y) { 0x333333 } else { 0xF6F6F7 }), Part::new(0, 20, 172, 80));
        assert_eq!(found(|_, y| if y == 60 { 0xD0D0D0 } else { 0xFFFFFF }), Part::new(0, 20, 300, 32));
        let before = |x: i32, y: i32| (4..20).contains(&x) && (24..34).contains(&y);
        assert_eq!(found(|x, y| if before(x, y) { 0x333333 } else { 0xFFFFFF }), Part::new(28, 20, 272, 80));
    }

    #[test]
    fn a_gradient_is_nothing_at_all() {
        let color = |x: i32, y: i32| ((x as u32 * 255 / 300) << 16) | (y as u32 * 2);
        assert_eq!(found(color), Part::new(0, 20, 300, 80));
    }

    #[test]
    fn nobody_can_tell_on_a_photo() {
        let color = |x: i32, y: i32| ((x * 7919 + y * 104_729) % 256) as u32 * 256;
        assert_eq!(found(color), Part::new(0, 0, 300, 100));
    }

    #[test]
    fn a_text_beyond_the_picture_has_no_space() {
        let pixels = [[255; 4]; 12];
        let image = Image::new(pixels.as_flattened(), 4, 3, 16).unwrap();
        let limits = Part::new(0, 0, 4, 3);
        for text in [Part::default(), Part::new(2, 1, 9, 1), Part::new(-1, 0, 2, 2)] {
            assert_eq!(clearing(&image, text, limits, 1.0), limits, "{text:?}");
        }
        assert_eq!(clearing(&image, Part::new(0, 0, 4, 3), limits, 1.0), limits);
    }
}
