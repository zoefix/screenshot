//! A text in the fonts of the system, to compare what is on the screen with it.

use screenshot_reading::is_dense;

use crate::fonts::{Family, Font};
use crate::frame::Frame;
use crate::hand::Hand;
use crate::languages::in_one_line;
use crate::style::BlockStyle;

/// Characters lower than this part of the highest one are small. The core goes by the same rule.
const SMALL: f64 = 0.8;
/// Characters that are narrower than this, compared with the size, are so in every font.
const HALF: f64 = 0.55;

/// All of it in one line, in points: from where the text begins, and from the line that it stands on.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Outline {
    pub ink: Frame,
    /// From the beginning of the text to its end, with the room that the last letter keeps on its right.
    pub width: f64,
    /// From the bottom of the lowest character to the top of the highest one, upwards from the line. Marks and small
    /// letters do not count.
    pub characters: (f64, f64),
    /// How far it is from the first letter to the last one, in this font and in others that it may well have been.
    pub lengths: Vec<f64>,
}

impl Outline {
    /// None when there is nothing to be seen.
    pub fn new(text: &str, hand: &Hand, style: &BlockStyle) -> Option<Self> {
        let text = in_one_line(text);
        let text = text.trim();
        let font = Font { has_air: false, ..style.font(style.size) };
        let strip = hand.strip(text, &font)?;
        let ink = strip.ink?;
        let other = match font.family {
            _ if style.is_dense => full_length(text, hand, &font).map(|more| ink.width() + more),
            Family::Interface => {
                let strip = hand.strip(text, &Font { family: Family::Former, ..font });
                strip.and_then(|strip| strip.ink).map(|ink| ink.width())
            }
            Family::Former | Family::Code => None,
        };
        let characters = if style.is_dense { extent(&hand.heights(text, &font)) } else { None };
        Some(Self {
            ink,
            width: strip.width,
            characters: characters.unwrap_or((-ink.bottom, -ink.top)),
            lengths: [Some(ink.width()), other].into_iter().flatten().collect(),
        })
    }

    /// The same at another size.
    pub fn scaled(self, by: f64) -> Self {
        let (bottom, top) = self.characters;
        Self {
            ink: self.ink.scaled(by),
            width: self.width * by,
            characters: (bottom * by, top * by),
            lengths: self.lengths.into_iter().map(|length| length * by).collect(),
        }
    }
}

/// How much longer a text is in a font that gives every character the same room. Most of those for Japanese and Korean
/// do, but not the ones that Windows has for its interface.
fn full_length(text: &str, hand: &Hand, font: &Font) -> Option<f64> {
    let (mut more, mut start) = (0.0, 0);
    for cluster in hand.clusters(text, font)? {
        let is_wide = text[start..].chars().next().is_some_and(is_dense);
        if is_wide && (HALF * font.size..font.size).contains(&cluster.width) {
            more += font.size - cluster.width;
        }
        start = cluster.end;
    }
    (more > 0.0).then_some(more)
}

/// From the bottom of the lowest to the top of the highest one, without those that are small.
pub(crate) fn extent(heights: &[(f64, f64)]) -> Option<(f64, f64)> {
    let highest = heights.iter().map(|(bottom, top)| top - bottom).fold(0.0, f64::max);
    let large = heights.iter().copied().filter(|(bottom, top)| top - bottom >= SMALL * highest);
    large.reduce(|(bottom, top), (low, high)| (bottom.min(low), top.max(high)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stand_in::hand;

    fn outline(text: &str, language: &str, is_dense: bool) -> Option<Outline> {
        Outline::new(text, &hand(language), &BlockStyle { is_dense, ..BlockStyle::new(20.0) })
    }

    #[test]
    fn small_characters_do_not_count() {
        assert_eq!(extent(&[(-2.0, 16.0), (-1.5, 15.0), (0.0, 3.0), (-3.0, 15.0)]), Some((-3.0, 16.0)));
        assert_eq!(extent(&[]), None);
    }

    #[test]
    fn knows_where_letters_are() {
        let found = outline("Hx\n", "en", false).unwrap();
        assert!(found.ink.left > 0.0 && found.ink.right < found.width && found.ink.bottom == 0.0, "{found:?}");
        // The height of a capital, and the one of a font that is not quite as wide.
        assert!((found.characters.1 - 14.0).abs() < 0.01 && found.characters.0 == 0.0, "{found:?}");
        assert!(found.lengths.len() == 2 && found.lengths[0] != found.lengths[1], "{found:?}");
        assert_eq!(outline("  ", "en", false), None);
    }

    #[test]
    fn narrow_characters_have_full_room_elsewhere() {
        let found = outline("設定を開く", "ja", true).unwrap();
        assert!(found.lengths.len() == 2 && found.lengths[1] > found.lengths[0] + 2.0, "{found:?}");
        assert_eq!(outline("設定", "ja", true).unwrap().lengths.len(), 1);
    }
}
