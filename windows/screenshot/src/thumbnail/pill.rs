//! Buttons with a word on them, for pictures and for dark glass.

use windows::core::Result;

use crate::canvas::{Easel, Font, Paint, Pen, Weight, white};

const WORDS: Font = Font::Words(13.0, Weight::Strong);
const SYMBOL: Font = Font::Symbols(12.0);
/// Between the symbol and the word.
const GAP: f32 = 7.0;
/// Nearly black.
pub const INK: Paint = [0.08, 0.08, 0.09, 1.0];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    /// What most people want, in the color of the system.
    Accent([u8; 3]),
    /// On a picture.
    Bright,
    /// On dark glass.
    Faint,
    /// On dark glass, and of no use at the moment.
    Off,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Label {
    pub symbol: Option<&'static str>,
    pub word: &'static str,
}

/// `place` is left, top, width and height in points. What is on it stands in the middle.
pub fn draw(
    easel: &Easel,
    pen: &Pen<'_>,
    place: [f32; 4],
    tone: Tone,
    label: Label,
    is_hovered: bool,
) -> Result<()> {
    let [left, top, width, height] = place;
    let (paint, ink) = match tone {
        Tone::Accent(accent) => {
            let light = if is_hovered { 0.12 } else { 0.0 };
            let [red, green, blue] = accent.map(|part| {
                let part = f32::from(part) / 255.0;
                part + (1.0 - part) * light
            });
            ([red, green, blue, 1.0], ink_on([red, green, blue]))
        }
        Tone::Bright => (white(if is_hovered { 1.0 } else { 0.84 }), INK),
        Tone::Faint => (white(if is_hovered { 0.26 } else { 0.16 }), white(1.0)),
        Tone::Off => (white(0.08), white(0.4)),
    };
    pen.fill(place, height / 2.0, paint)?;
    if matches!(tone, Tone::Accent(_)) {
        pen.outline(place, height / 2.0, 1.0, white(0.22))?;
    }
    let middle = top + height / 2.0;
    let word = easel.letters.lay_out(label.word, WORDS)?.1;
    let symbol = match label.symbol {
        Some(symbol) => easel.letters.lay_out(symbol, SYMBOL)?.1 + GAP,
        None => 0.0,
    };
    let start = left + (width - symbol - word) / 2.0;
    if let Some(symbol) = label.symbol {
        pen.write(symbol, SYMBOL, start, middle + 0.5, ink)?;
    }
    pen.write(label.word, WORDS, start + symbol, middle - 0.5, ink).map(|_| ())
}

/// White or black, whichever can be read better on a color. White is preferred as long as large text can be read well,
/// as on the bar next to a selection.
fn ink_on(color: [f32; 3]) -> Paint {
    let [red, green, blue] =
        color.map(|part| if part <= 0.040_45 { part / 12.92 } else { ((part + 0.055) / 1.055).powf(2.4) });
    let light = 0.2126 * red + 0.7152 * green + 0.0722 * blue;
    if 1.05 / (light + 0.05) >= 3.0 { white(1.0) } else { [0.0, 0.0, 0.0, 0.9] }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_can_be_read_on_any_accent() {
        assert_eq!(ink_on([0.0, 0.47, 0.83]), white(1.0));
        assert_eq!(ink_on([1.0, 0.72, 0.0])[0], 0.0);
    }
}
