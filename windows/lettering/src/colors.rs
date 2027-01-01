//! Colors as numbers, `0xRRGGBB`, and what people can read.

const WHITE: u32 = 0xFF_FFFF;
const BLACK: u32 = 0;

/// Below this nobody has read the original either, so it was measured wrong. What is pale on purpose, such as the text
/// of a button that is off, has more.
const LEAST_CONTRAST: f64 = 1.5;
pub(crate) const GOOD_CONTRAST: f64 = 3.0;

fn channels(color: u32) -> [u8; 3] {
    let [_, red, green, blue] = color.to_be_bytes();
    [red, green, blue]
}

pub(crate) fn packed([red, green, blue]: [u8; 3]) -> u32 {
    u32::from_be_bytes([0, red, green, blue])
}

/// The color of the letters, or a clearer one when it can hardly be told from what is behind.
pub(crate) fn readable(color: u32, background: u32) -> u32 {
    if contrast(color, background) >= LEAST_CONTRAST {
        return color;
    }
    // Further away from the background, on the side on which the letters are.
    let own = if luminance(color) > luminance(background) { WHITE } else { BLACK };
    let target = if contrast(own, background) >= GOOD_CONTRAST { own } else { own ^ WHITE };
    let clearer = |step: i32| mixed(color, target, f64::from(step) / 20.0);
    (1..=20).map(clearer).find(|color| contrast(*color, background) >= GOOD_CONTRAST).unwrap_or(target)
}

/// As the guidelines for accessible web pages define it, from 1 to 21.
pub(crate) fn contrast(one: u32, other: u32) -> f64 {
    let (one, other) = (luminance(one), luminance(other));
    (one.max(other) + 0.05) / (one.min(other) + 0.05)
}

pub(crate) fn is_light(color: u32) -> bool {
    contrast(color, BLACK) > contrast(color, WHITE)
}

fn luminance(color: u32) -> f64 {
    let [red, green, blue] = channels(color).map(|channel| {
        let value = f64::from(channel) / 255.0;
        if value <= 0.04045 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) }
    });
    0.2126 * red + 0.7152 * green + 0.0722 * blue
}

fn mixed(one: u32, other: u32, share: f64) -> u32 {
    let (one, other) = (channels(one), channels(other));
    packed(std::array::from_fn(|index| {
        let (from, to) = (f64::from(one[index]), f64::from(other[index]));
        (from + (to - from) * share).round() as u8
    }))
}

/// Whether two colors are the same but for the errors of measuring them.
pub(crate) fn is_alike(one: u32, other: u32) -> bool {
    channels(one).into_iter().zip(channels(other)).all(|(one, other)| one.abs_diff(other) <= 48)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_stay_unless_nobody_could_read_them() {
        // The label of a blue button and of a green one, the text of one that is off, and what a field says while it is
        // empty.
        let usual = [
            (0x1C1C1E, 0xFFFFFF),
            (0xFFFFFF, 0x007AFF),
            (0xFFFFFF, 0x34C759),
            (0xBFBFBF, 0xFFFFFF),
            (0xC5C5C7, 0xFFFFFF),
        ];
        for (color, background) in usual {
            assert_eq!(readable(color, background), color, "{color:06X}");
        }
        let (gray, pale) = (readable(0xF2F2F2, 0xFFFFFF), readable(0x262626, 0x202020));
        assert!(contrast(gray, 0xFFFFFF) >= 3.0 && gray < 0xF2F2F2, "{gray:06X}");
        assert!(contrast(pale, 0x202020) >= 3.0 && pale > 0x262626, "{pale:06X}");
        // Nothing is lighter than white, so it goes the other way.
        assert!(contrast(readable(0xFFFFFF, 0xF0F0F0), 0xF0F0F0) >= 3.0);
    }

    #[test]
    fn contrast_is_that_of_the_guidelines() {
        assert!((contrast(0, 0xFFFFFF) - 21.0).abs() < 0.01 && (contrast(0x808080, 0x808080) - 1.0).abs() < 0.01);
        assert!(is_light(0xFFFFFF) && is_light(0xFFCC00) && !is_light(0x1C1C1E));
    }

    #[test]
    fn measuring_is_never_exact() {
        assert!(is_alike(0x1C1C1E, 0x30302A) && !is_alike(0x1C1C1E, 0x8E8E93));
        assert_eq!(packed([0x0A, 0x6E, 0xE6]), 0x0A6EE6);
    }
}
