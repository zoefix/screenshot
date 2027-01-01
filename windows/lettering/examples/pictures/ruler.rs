//! How far the letters of a text reach, compared with the size of its font. The check measures on its own, so that an
//! error of what it checks cannot hide behind itself.

use screenshot_lettering::{Family, Font, Fonts};
use screenshot_reading::is_dense;

/// In points. All other sizes have the same proportions.
const SIZE: f64 = 16.0;

#[derive(Debug, Clone, Copy)]
pub struct Ruler {
    /// From the line on which the text stands up to its highest letter, and down to its lowest one.
    pub top: f64,
    pub bottom: f64,
    /// How high above that line people see the middle: half way up the capital letters, or in the middle of the
    /// characters in Chinese, Japanese and Korean.
    pub middle: f64,
}

impl Ruler {
    /// The font is an ordinary one, or one for code.
    pub fn new(fonts: &dyn Fonts, text: &str, language: &str, family: Family) -> Self {
        let font = Font::new(family, SIZE);
        // From the lowest to the highest point of some letters.
        let reach = |text: &str| {
            let ink = fonts.strip(text, language, &font).and_then(|strip| strip.ink);
            ink.map_or((0.0, 0.0), |ink| (-ink.bottom / SIZE, -ink.top / SIZE))
        };
        let (low, high) = reach(text);
        let mut characters: Vec<char> = text.chars().filter(|letter| is_dense(*letter)).collect();
        characters.sort_unstable();
        characters.dedup();
        let reaches: Vec<(f64, f64)> = characters.iter().map(|letter| reach(letter.encode_utf8(&mut [0; 4]))).collect();
        let highest = reaches.iter().map(|(low, high)| high - low).fold(0.0, f64::max);
        // Signs such as 、 and small letters say nothing about it.
        let large = reaches.into_iter().filter(|(low, high)| high - low >= 0.8 * highest);
        let (from, to) = large
            .reduce(|(low, high), (other_low, other_high)| (low.min(other_low), high.max(other_high)))
            .unwrap_or_else(|| reach("H"));
        Self { top: high, bottom: -low, middle: (from + to) / 2.0 }
    }

    /// As much of a text as fits into a line that is so many times as wide as the font is large.
    pub fn beginning<'a>(fonts: &dyn Fonts, text: &'a str, language: &str, width: f64) -> &'a str {
        let clusters = fonts.clusters(text, language, &Font::new(Family::Interface, SIZE)).unwrap_or_default();
        let (mut reach, mut end) = (0.0, 0);
        for cluster in clusters {
            reach += cluster.width / SIZE;
            if reach > width && end > 0 {
                break;
            }
            end = cluster.end;
        }
        &text[..end]
    }
}
