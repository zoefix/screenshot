//! How well everything has to be told apart, which people decide for the whole system. Few places draw on glass, and
//! they ask here what becomes of a color.

use std::sync::atomic::{AtomicU8, Ordering};

/// Red, green, blue and opacity, from 0 to 1.
type Paint = [f32; 4];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Contrast {
    Usual,
    /// Nothing shines through the glass.
    Solid,
    /// The glass is black and has a white line around it, and what is on it is white.
    High,
}

const WHITE: Paint = [1.0; 4];
const BLACK: Paint = [0.0, 0.0, 0.0, 1.0];
/// What is of no use at the moment, and lines that only divide. It can still be read on black.
const GRAY: Paint = [0.62, 0.62, 0.62, 1.0];
/// Below words that the pointer is on, or that are chosen.
const LIT: Paint = [0.2, 0.2, 0.2, 1.0];
/// Colors with less difference between their parts than this count as gray.
const GRAYISH: f32 = 0.07;
/// Of the glass that something translucent usually lies on.
const GLASS: f32 = 0.1;

static CURRENT: AtomicU8 = AtomicU8::new(Contrast::Usual as u8);

/// How much light a color gives, from 0 to 1, as WCAG defines it.
pub fn light(color: [f32; 3]) -> f32 {
    let [red, green, blue] =
        color.map(|part| if part <= 0.040_45 { part / 12.92 } else { ((part + 0.055) / 1.055).powf(2.4) });
    0.2126 * red + 0.7152 * green + 0.0722 * blue
}

/// White or black, whichever can be read better on a color. White is preferred as long as large text can be read well.
pub fn ink_on(color: [f32; 3]) -> Paint {
    if 1.05 / (light(color) + 0.05) >= 3.0 { WHITE } else { [0.0, 0.0, 0.0, 0.9] }
}

fn split([red, green, blue, opacity]: Paint) -> ([f32; 3], f32) {
    ([red, green, blue], opacity)
}

fn opaque([red, green, blue]: [f32; 3]) -> Paint {
    [red, green, blue, 1.0]
}

fn is_gray(color: [f32; 3]) -> bool {
    color.iter().all(|part| (part - color[0]).abs() < GRAYISH)
}

/// How bright something gray looks on glass.
fn glow(color: [f32; 3], opacity: f32) -> f32 {
    color[1] * opacity + GLASS * (1.0 - opacity)
}

/// The nearest color that is seen seven times as well as black.
fn brightened(color: [f32; 3]) -> [f32; 3] {
    let lighter = |step: u8| color.map(|part| part + (1.0 - part) * f32::from(step) / 20.0);
    (0..20).map(lighter).find(|color| light(*color) >= 0.3).unwrap_or([1.0; 3])
}

/// The nearest color on which white or black is seen seven times as well.
fn grounded(color: [f32; 3]) -> [f32; 3] {
    let darker = |step: u8| color.map(|part| part * f32::from(step) / 20.0);
    if ink_on(color) != WHITE {
        return color;
    }
    (0..=20).rev().map(darker).find(|color| light(*color) <= 0.1).unwrap_or([0.0; 3])
}

impl Contrast {
    const ALL: [Self; 3] = [Self::Usual, Self::Solid, Self::High];

    /// What the user wants, as far as is known.
    pub fn current() -> Self {
        Self::ALL.get(usize::from(CURRENT.load(Ordering::Relaxed))).copied().unwrap_or(Self::Usual)
    }

    /// From now on. What is open already stays as it is.
    pub fn follow(self) {
        CURRENT.store(self as u8, Ordering::Relaxed);
    }

    /// What becomes of words, lines and pictures on glass.
    pub fn ink(self, paint: Paint) -> Paint {
        let (color, opacity) = split(paint);
        if self != Self::High || opacity <= 0.0 {
            return paint;
        }
        if !is_gray(color) {
            return opaque(brightened(color));
        }
        match glow(color, opacity) {
            glow if glow >= 0.6 => WHITE,
            glow if glow >= 0.2 => GRAY,
            _ => BLACK,
        }
    }

    /// What becomes of something on glass that words lie on, and the color of the line that it needs around it.
    pub fn ground(self, paint: Paint) -> (Paint, Option<Paint>) {
        let (color, opacity) = split(paint);
        if self != Self::High || opacity <= 0.0 {
            return (paint, None);
        }
        if !is_gray(color) {
            return (opaque(grounded(color)), None);
        }
        match glow(color, opacity) {
            glow if glow >= 0.6 => (WHITE, None),
            glow if glow >= 0.22 => (LIT, Some(WHITE)),
            glow if glow >= 0.15 => (BLACK, Some(GRAY)),
            _ => (BLACK, None),
        }
    }

    /// What becomes of a spot whose color says something, such as the one to draw with.
    pub fn spot(self, paint: Paint) -> Paint {
        let (color, opacity) = split(paint);
        if self != Self::High || opacity <= 0.0 || is_gray(color) { self.ink(paint) } else { opaque(color) }
    }

    /// How thick a line is.
    pub fn line(self, width: f32) -> f32 {
        if self == Self::High { width * 1.3 } else { width }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn white(opacity: f32) -> Paint {
        [1.0, 1.0, 1.0, opacity]
    }

    fn ratio(one: Paint, other: Paint) -> f32 {
        let (one, other) = (light(split(one).0) + 0.05, light(split(other).0) + 0.05);
        one.max(other) / one.min(other)
    }

    #[test]
    fn words_can_be_read_on_any_accent() {
        assert_eq!(ink_on([0.0, 0.47, 0.83]), WHITE);
        assert_eq!(ink_on([0.89, 0.0, 0.55]), WHITE);
        assert_eq!(ink_on([1.0, 0.72, 0.0])[0], 0.0);
        assert_eq!(ink_on([1.0, 1.0, 1.0])[0], 0.0);
    }

    #[test]
    fn usually_everything_stays_what_it_is() {
        for contrast in [Contrast::Usual, Contrast::Solid] {
            for paint in [white(0.14), white(0.9), [0.9, 0.2, 0.1, 0.5]] {
                assert_eq!(contrast.ink(paint), paint);
                assert_eq!(contrast.ground(paint), (paint, None));
                assert_eq!(contrast.spot(paint), paint);
            }
            assert_eq!(contrast.line(1.4), 1.4);
        }
    }

    #[test]
    fn words_on_black_are_seen_seven_times_as_well() {
        let inks = [white(1.0), white(0.62), white(0.32), white(0.14), [0.43, 0.43, 0.44, 1.0], [0.91, 0.24, 0.2, 1.0]];
        for ink in inks {
            let ink = Contrast::High.ink(ink);
            assert_eq!(ink[3], 1.0);
            assert!(ratio(ink, BLACK) >= 7.0, "{ink:?}");
        }
        assert_eq!(Contrast::High.ink(white(0.9)), WHITE);
        assert_eq!(Contrast::High.ink([0.13, 0.13, 0.14, 1.0]), BLACK);
        assert_eq!(Contrast::High.ink(white(0.0)), white(0.0));
    }

    #[test]
    fn words_on_a_color_are_as_well() {
        for color in [[0.91, 0.24, 0.2], [0.0, 0.47, 0.83], [1.0, 0.72, 0.0], [0.2, 0.6, 0.2]] {
            let (ground, _) = Contrast::High.ground(opaque(color));
            let ink = Contrast::High.ink(ink_on(color));
            assert!(ratio(ink, ground) >= 7.0, "{color:?} becomes {ground:?}");
        }
        for opacity in [0.07, 0.16, 0.29] {
            let (ground, line) = Contrast::High.ground(white(opacity));
            assert!(ratio(WHITE, ground) >= 7.0 && line.is_some());
        }
        assert_eq!(Contrast::High.ground(white(0.84)), (WHITE, None));
    }

    #[test]
    fn a_color_to_draw_with_is_shown_as_it_is() {
        assert_eq!(Contrast::High.spot([0.04, 0.52, 1.0, 1.0]), [0.04, 0.52, 1.0, 1.0]);
        assert_eq!(Contrast::High.spot(white(0.5)), GRAY);
    }
}
