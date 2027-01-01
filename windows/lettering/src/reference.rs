//! Letters whose size and weight are known, seen with the eyes of the core. It was made for the fonts of a Mac and for
//! how a Mac draws them. About others it is a little wrong, but always in the same way, and this tells how.

use screenshot_image::{Image, Pixel, TextLook, text_look};

use crate::fonts::{Family, Font, Line, Piece};
use crate::frame::{Frame, Part};
use crate::hand::Hand;
use crate::languages;
use crate::outline::extent;
use crate::style::WEIGHTS;

/// In half points. Smaller and larger letters look like the smallest and the largest of these.
const HALVES: (f64, f64) = (12.0, 64.0);
/// More than any sheet of letters has on one side, in pixels.
const LONGEST: f64 = 16_000.0;
/// Measured heights that are further off than this are no heights of letters.
const MOST_OFF: f64 = 0.2;
/// Less is no difference between ordinary and bold letters.
const LEAST_DIFFERENCE: f64 = 40.0;

const BLACK: Pixel = [0, 0, 0, u8::MAX];
const WHITE: Pixel = [u8::MAX; 4];

/// What the core sees in letters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Kind {
    /// Characters of Chinese, Japanese or Korean.
    Dense,
    /// Small letters, and some that are as high as capitals.
    High,
    /// Nothing but small letters, which it takes for capitals.
    Low,
}

/// Letters that the core sees in the same way.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Key {
    family: Family,
    kind: Kind,
    /// They are lighter than what is behind them.
    is_light: bool,
    halves: u32,
    /// Pixels per point, as bits.
    scale: u64,
}

impl Key {
    pub fn new(look: &TextLook, family: Family, kind: Kind, size: f64, scale: f64) -> Self {
        let light = |color: [u8; 3]| color.into_iter().map(u32::from).sum::<u32>();
        Self {
            family,
            kind,
            is_light: light(look.color) > light(look.background),
            halves: (2.0 * size).round().clamp(HALVES.0, HALVES.1) as u32,
            scale: scale.to_bits(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Reference {
    /// What the core says about letters of each of the `WEIGHTS`.
    weights: [f64; 3],
    /// How high it finds them, compared with how high they are.
    height: f64,
}

impl Reference {
    pub fn new(hand: &Hand, key: &Key) -> Option<Self> {
        let (size, scale) = (f64::from(key.halves) / 2.0, f64::from_bits(key.scale));
        let sample = match key.kind {
            Kind::Dense => languages::characters(hand.language()),
            Kind::High => "Hamburgefonstiv",
            Kind::Low => "some reason",
        };
        let fonts = WEIGHTS.map(|weight| Font { weight, ..Font::new(key.family, size) });
        // One below the other, with room for two more lines between them.
        let lines = [2.0, 5.0, 8.0].map(|down| [Line { text: sample.to_owned(), x: size, y: down * size }]);
        let mut inks = Vec::with_capacity(lines.len());
        for (font, [line]) in fonts.iter().zip(&lines) {
            inks.push(hand.strip(sample, font)?.ink?.moved(line.x, line.y).scaled(scale));
        }
        let whole = Frame::around(inks.iter().copied())?.grown(size * scale, size * scale);
        if whole.right.max(whole.bottom) > LONGEST {
            return None;
        }

        let sheet = Part::new(0, 0, whole.right.ceil() as i32, whole.bottom.ceil() as i32);
        let (ink, paper) = if key.is_light { (0xFF_FFFF, BLACK) } else { (0, WHITE) };
        let pieces: Vec<Piece<'_>> = fonts
            .into_iter()
            .zip(&lines)
            .map(|(font, lines)| Piece {
                lines,
                font,
                color: ink,
                stretch: 1.0,
                scale,
                origin: (0.0, 0.0),
                clip: sheet,
            })
            .collect();
        let (width, height) = (sheet.width() as usize, sheet.height() as usize);
        let mut pixels = hand.draw((width as u32, height as u32), &pieces)?;
        for pixel in &mut pixels {
            *pixel = over(*pixel, paper);
        }
        let image = Image::new(pixels.as_flattened(), width, height, width * 4).ok()?;
        let look = |ink: &Frame| {
            let line = Part::around(*ink, sheet).grown(1).shared_with(sheet);
            text_look(&image, line.into(), scale, key.kind == Kind::Dense)
        };
        let looks = inks.iter().map(look).collect::<Option<Vec<_>>>()?;

        let truth = match key.kind {
            Kind::Dense => extent(&hand.heights(sample, &fonts[0])).map(|(bottom, top)| top - bottom)?,
            Kind::High => hand.proportions(key.family).capitals * size,
            Kind::Low => -hand.strip(sample, &fonts[0])?.ink?.top,
        };
        let height = looks.first()?.height / (truth * scale);
        let weights = [0, 1, 2].map(|index: usize| looks[index].weight);
        ((height - 1.0).abs() <= MOST_OFF).then_some(Self { weights, height })
    }

    /// What a height that the core has found really is.
    pub fn height(&self, found: f64) -> f64 {
        found / self.height
    }

    /// The same for a weight.
    pub fn weight(&self, found: f64) -> f64 {
        let ([regular, strong, bold], [least, medium, most]) = (self.weights, WEIGHTS);
        if bold - regular < LEAST_DIFFERENCE {
            return found;
        }
        let between = |(low, lower): (f64, f64), (high, higher): (f64, f64)| {
            lower + (higher - lower) * (found - low) / (high - low)
        };
        if found <= regular {
            least
        } else if found < strong {
            between((regular, least), (strong, medium))
        } else if found < bold {
            between((strong.max(regular), medium), (bold, most))
        } else {
            most
        }
    }
}

/// A pixel, and whatever it lets through of the one below it. Both are premultiplied.
pub(crate) fn over(above: Pixel, below: Pixel) -> Pixel {
    let rest = u16::from(u8::MAX - above[3]);
    std::array::from_fn(|channel| {
        let through = (u16::from(below[channel]) * rest + 127) / 255;
        above[channel].saturating_add(through as u8)
    })
}

#[cfg(test)]
mod tests {
    use screenshot_image::Rect;

    use super::*;
    use crate::stand_in::hand;

    fn look(color: [u8; 3], background: [u8; 3]) -> TextLook {
        let ink = Rect { x: 0, y: 0, width: 1, height: 1 };
        TextLook { color, background, weight: 400.0, height: 10.0, base: None, is_monospaced: false, ink }
    }

    #[test]
    fn one_pixel_lies_over_another() {
        assert_eq!(over([1, 2, 3, 255], WHITE), [1, 2, 3, 255]);
        assert_eq!(over([0; 4], [9, 8, 7, 200]), [9, 8, 7, 200]);
        assert_eq!(over([0, 0, 0, 128], WHITE), [127, 127, 127, 255]);
    }

    #[test]
    fn weights_follow_those_that_are_known() {
        let reference = Reference { weights: [400.0, 500.0, 620.0], height: 0.95 };
        let weights = [400.0, 450.0, 500.0, 560.0, 620.0, 700.0].map(|found| reference.weight(found));
        assert_eq!(weights, [400.0, 500.0, 600.0, 650.0, 700.0, 700.0]);
        assert!((reference.height(19.0) - 20.0).abs() < 1e-9);
        // Nobody can tell anything by these.
        let blind = Reference { weights: [400.0, 400.0, 410.0], height: 1.0 };
        assert_eq!(blind.weight(405.0), 405.0);
        // A font without semibold letters has bold ones in their place.
        let plain = Reference { weights: [400.0, 650.0, 650.0], height: 1.0 };
        assert_eq!([525.0, 650.0].map(|found| plain.weight(found)), [500.0, 700.0]);
    }

    #[test]
    fn the_core_finds_letters_of_the_system() {
        for (language, kind) in [("en", Kind::High), ("en", Kind::Low), ("zh-Hant", Kind::Dense)] {
            for (color, background) in [([0; 3], [255; 3]), ([255; 3], [0, 60, 200])] {
                let look = look(color, background);
                let found = hand(language).reference(&look, Family::Interface, kind, 14.0, 2.0);
                let Reference { weights: [regular, strong, bold], .. } = found.expect("letters can be seen");
                assert!(regular < strong && strong <= bold, "{language}, {kind:?}: {found:?}");
            }
        }
    }

    #[test]
    fn sizes_that_are_hardly_different_are_the_same() {
        let look = look([0; 3], [255; 3]);
        let key = |size: f64| Key::new(&look, Family::Interface, Kind::High, size, 1.5);
        assert!(key(13.1) == key(12.9) && key(13.0) != key(13.5) && key(70.0) == key(300.0) && key(1.0) == key(6.0));
    }
}
