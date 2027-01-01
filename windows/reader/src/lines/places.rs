//! Where every letter of a line begins and ends.
//!
//! The model names the steps in which it has seen a letter, and a step is about half as wide as one. So what is known
//! is about where the middle of each letter is, and the rest follows from how wide letters are in any font. Between
//! words it often sees nothing where a space should be, above all next to Chinese and Japanese, and then the space
//! comes from the distance between the letters.

use screenshot_reading::is_dense;

use super::decoder::Seen;
use super::ink::Ink;
use super::korean::is_korean;

/// The least gap between two words in font sizes. Letters of the same word are less than half as far apart.
const GAP: f32 = 0.2;
/// What a letter keeps for itself beside it.
const BESIDE: f32 = 0.05;
/// A 1 is as wide as all other digits, and has nothing on both sides.
const AROUND_ONE: f32 = 0.11;
/// How large the font can be in a line of this height, in shares of it.
const SIZES: (f32, f32) = (0.55, 1.2);

/// A letter from its left edge to its right one, in pixels of the strip.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placed {
    pub letter: char,
    pub from: f32,
    pub to: f32,
}

/// A line as the model has seen it.
pub struct Strip<'a> {
    pub seen: &'a [Seen<'a>],
    /// How many pixels a step has.
    pub step: f32,
    /// Of the whole line, without what was added at its end.
    pub width: f32,
    pub height: f32,
    pub ink: &'a Ink,
}

impl Strip<'_> {
    /// All letters, with the spaces that the model has missed.
    pub fn letters(&self) -> Vec<Placed> {
        let Some((first, last)) = self.seen.first().zip(self.seen.last()) else { return Vec::new() };
        let size = self.size();
        let gaps = self.gaps(size);
        let mut letters = Vec::with_capacity(self.seen.len() + 8);
        // A line begins where its box does, unless there is something else before it, such as a symbol.
        let start = self.middle(first) - width(first) * size / 2.0;
        let end = self.middle(last) + width(last) * size / 2.0;
        // The model sees some letters in what was added at the end.
        let inside = |place: f32| place.clamp(0.0, self.width);
        // The box of a line is a little larger than its letters. Most of all in short lines it matters by how much.
        let beside = BESIDE * size;
        let (middle, other) = (self.middle(first), self.middle(last));
        let edges = (self.ink.first().unwrap_or(0.0) - beside, self.ink.last().unwrap_or(self.width) + beside);
        let edges = (edges.0.min(middle - size / 4.0), edges.1.max(other + size / 4.0));
        let mut from = inside(if start < size / 2.0 { edges.0 } else { start });
        for (index, seen) in self.seen.iter().enumerate() {
            let gap = gaps.get(index).copied().flatten().map(|(start, end)| (inside(start), inside(end)));
            let to = match (gap, self.seen.get(index + 1)) {
                (Some((start, _)), _) => start,
                (None, Some(next)) => {
                    let (middle, share) = (self.middle(seen), width(seen) / (width(seen) + width(next)));
                    let usual = middle + (self.middle(next) - middle) * share;
                    self.between(seen, next, size).unwrap_or(usual)
                }
                (None, None) if self.width - end < size / 2.0 => edges.1,
                (None, None) => end,
            };
            let to = inside(to);
            place(seen.text, from, to, &mut letters);
            from = to;
            if let Some((start, end)) = gap {
                letters.push(Placed { letter: ' ', from: start, to: end });
                from = end;
            }
        }
        letters
    }

    /// The middle of the room between a sign and the character behind it. It may be a space that the model has missed.
    fn between(&self, one: &Seen<'_>, other: &Seen<'_>, size: f32) -> Option<f32> {
        let is_sign = |seen: &Seen<'_>| seen.text.chars().all(|letter| letter.is_ascii_punctuation());
        let is_character = |seen: &Seen<'_>| seen.text.chars().all(|letter| is_dense(letter) && letter.is_alphabetic());
        if !is_sign(one) || !is_character(other) {
            return None;
        }
        let (start, end) = self.ink.gap(self.middle(one), self.middle(other))?;
        (end - start >= GAP * size).then_some((start + end) / 2.0)
    }

    fn middle(&self, seen: &Seen<'_>) -> f32 {
        (seen.first + seen.last + 1) as f32 * self.step / 2.0
    }

    /// Of the font, in pixels. It follows from how far the letters are apart.
    pub fn size(&self) -> f32 {
        let pairs = self.seen.windows(2).map(|pair| {
            let usual = (width(&pair[0]) + width(&pair[1])) / 2.0;
            (self.middle(&pair[1]) - self.middle(&pair[0]), usual)
        });
        // Columns of a table may be in the same line, with nothing in between.
        let near = pairs.filter(|(distance, usual)| *distance <= 2.0 * self.height * usual);
        let (length, usual) = near.fold((0.0, 0.0), |sum, pair| (sum.0 + pair.0, sum.1 + pair.1));
        let size = if usual > 0.0 { length / usual } else { self.height * 0.9 };
        size.clamp(SIZES.0 * self.height, SIZES.1 * self.height)
    }

    /// Where a space is missing between two letters. It takes both: steps in which the model has seen nothing, and a
    /// gap in the picture at that place that is wider than those between the other letters.
    fn gaps(&self, size: f32) -> Vec<Option<(f32, f32)>> {
        let gap = |pair: &[Seen<'_>]| {
            let may_be_apart = is_spaced(&pair[1]) && (is_spaced(&pair[0]) || ends_before(&pair[0], &pair[1]));
            may_be_apart.then(|| self.ink.gap(self.middle(&pair[0]), self.middle(&pair[1])).unwrap_or_default())
        };
        let gaps: Vec<Option<(f32, f32)>> = self.seen.windows(2).map(gap).collect();
        let inside = self.seen.windows(2).zip(&gaps).filter(|(pair, _)| is_spaced(&pair[0]));
        let mut widths: Vec<f32> = inside.filter_map(|(_, gap)| gap.map(|(start, end)| end - start)).collect();
        widths.sort_by(f32::total_cmp);
        let usual = widths.get(widths.len().saturating_sub(1) / 2).copied().unwrap_or(0.0);
        let is_space = |pair: &[Seen<'_>], (start, end): (f32, f32)| {
            let (one, other) = (&pair[0], &pair[1]);
            let has_one = [one, other].iter().any(|seen| seen.text == "1");
            let least = (GAP + if has_one { AROUND_ONE } else { 0.0 }) * size;
            let distance = self.middle(other) - self.middle(one);
            // Digits all take up the same room, and nobody can tell how wide a gap between them has to be.
            !(is_digit(one) && is_digit(other))
                && other.first > one.last + 1
                && distance >= (width(one) + width(other)) / 2.0 * size
                && end - start >= least
                && end - start > 2.0 * usual + 1.0
        };
        let pairs = self.seen.windows(2).zip(gaps);
        pairs.map(|(pair, gap)| gap.filter(|&gap| is_space(pair, gap))).collect()
    }
}

/// Of a word that stands between spaces.
fn is_spaced(seen: &Seen<'_>) -> bool {
    seen.text.chars().all(|letter| letter.is_alphanumeric() && (!is_dense(letter) || is_korean(letter)))
}

/// Whether a sentence in Korean, or a part of it, ends before another one.
fn ends_before(sign: &Seen<'_>, next: &Seen<'_>) -> bool {
    matches!(sign.text, "." | "," | "?" | "!") && next.text.starts_with(is_korean)
}

fn is_digit(seen: &Seen<'_>) -> bool {
    seen.text.chars().all(|letter| letter.is_ascii_digit())
}

/// In font sizes, as in the fonts of interfaces and web pages. A single letter may be a good deal off, a whole line
/// only by a few percent.
fn width(seen: &Seen<'_>) -> f32 {
    let width = |letter: char| match letter {
        'i' | 'j' | 'l' | 'I' | ' ' | '.' | ',' | ':' | ';' | '!' | '|' | '\'' | '‘' | '’' | '·' => 0.27,
        'f' | 'r' | 't' | '(' | ')' | '[' | ']' | '{' | '}' | '/' | '\\' | '"' | '“' | '”' | '*' => 0.36,
        'm' | 'w' | 'M' | 'W' | '@' | '%' | '—' | '…' => 0.86,
        'A'..='Z' | '&' | '#' | '+' | '=' | '<' | '>' | '~' => 0.67,
        _ if is_dense(letter) => 1.0,
        _ => 0.55,
    };
    seen.text.chars().map(width).sum()
}

/// What the model takes for one letter may be several.
fn place(text: &str, from: f32, to: f32, letters: &mut Vec<Placed>) {
    let count = text.chars().count() as f32;
    let edge = |index: usize| from + (to - from) * index as f32 / count;
    letters.extend(text.chars().enumerate().map(|(index, letter)| Placed {
        letter,
        from: edge(index),
        to: edge(index + 1),
    }));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pixels::Pixels;
    use crate::pixels::testing::drawn;

    const STEP: f32 = 8.0;
    const SIZE: f32 = 40.0;
    const HEIGHT: usize = 48;

    /// A line in a font of 40 pixels, in which every letter is a block with a little room on both sides.
    struct Page {
        /// The letters, and the step in which the model has seen each of them.
        letters: Vec<(String, usize)>,
        strip: Pixels<'static>,
    }

    fn pixels(letter: char) -> usize {
        let text = letter.to_string();
        (width(&Seen { text: &text, first: 0, last: 0 }) * SIZE).round() as usize
    }

    impl Page {
        /// The model overlooks the spaces that are written as `_`. `tracking` is how many pixels there are between all
        /// letters on top of the usual ones.
        fn new(text: &str, tracking: usize) -> Self {
            let (mut letters, mut row) = (Vec::new(), String::new());
            for letter in text.chars() {
                let all = pixels(if letter == '_' { ' ' } else { letter });
                let middle = row.len() + all / 2;
                if letter == '_' || letter == ' ' {
                    row.push_str(&".".repeat(all));
                } else {
                    let room = ".".repeat(if letter == '1' { 6 } else { 2 });
                    row.extend([room.as_str(), &"#".repeat(all - 2 * room.len()), &room, &".".repeat(tracking)]);
                }
                if letter != '_' {
                    letters.push((letter.to_string(), middle / STEP as usize));
                }
            }
            // The letters fill a part of the height, as ordinary ones do.
            let empty = ".".repeat(row.len());
            let row = |y: usize| if (18..30).contains(&y) { row.as_str() } else { empty.as_str() };
            Self { letters, strip: drawn(&std::array::from_fn::<_, HEIGHT, _>(row)) }
        }

        fn placed(&self) -> Vec<Placed> {
            let letters = self.letters.iter();
            let seen: Vec<Seen<'_>> = letters.map(|(text, step)| Seen { text, first: *step, last: *step }).collect();
            let (width, height) = (self.strip.width as f32, HEIGHT as f32);
            Strip { seen: &seen, step: STEP, width, height, ink: &Ink::of(&self.strip) }.letters()
        }

        fn text(&self) -> String {
            self.placed().iter().map(|placed| placed.letter).collect()
        }
    }

    #[test]
    fn a_wide_gap_is_a_space() {
        for (page, expected) in [
            ("開啟Google_Chrome瀏覽器", "開啟Google Chrome瀏覽器"),
            ("使用Visual Studio_Code編輯", "使用Visual Studio Code編輯"),
            ("安裝Windows_11更新", "安裝Windows 11更新"),
            ("the_quick_brown_fox", "the quick brown fox"),
            ("강을_따라 더_긴 길로", "강을 따라 더 긴 길로"),
            ("좋아요.__텐트를 가져갈게요", "좋아요. 텐트를 가져갈게요"),
        ] {
            assert_eq!(Page::new(page, 0).text(), expected);
        }
    }

    #[test]
    fn a_narrow_one_is_none() {
        // Ones have room around them, letters may be far apart, and between two characters there is no space.
        for page in
            ["版本v1.11已更新", "H1N1與x86", "設定iPhone", "illustrated", "螢幕_截圖", "설정을열기", "설정,열기"]
        {
            assert_eq!(Page::new(page, 0).text(), page.replace('_', ""), "{page}");
        }
        assert_eq!(Page::new("SETTINGS", 14).text(), "SETTINGS");
        assert_eq!(Page::new("Tel_0912_345", 0).text(), "Tel 0912345");
    }

    #[test]
    fn letters_follow_each_other() {
        let page = Page::new("把Hello_world貼上", 0);
        let placed = page.placed();
        assert_eq!((placed[0].from, placed[placed.len() - 1].to), (0.0, page.strip.width as f32));
        assert!(placed.windows(2).all(|pair| pair[0].to == pair[1].from && pair[0].from < pair[0].to));
        // Nobody is off by more than a step.
        let mut start = 0.0;
        for (placed, letter) in placed.iter().zip("把Hello world貼上".chars()) {
            assert!((placed.from - start).abs() <= STEP, "{letter}: {} instead of {start}", placed.from);
            start += pixels(letter) as f32;
        }
    }

    #[test]
    fn a_comment_begins_behind_its_sign() {
        let page = Page::new("//__設定", 0);
        let placed = page.placed();
        assert_eq!(page.text(), "//設定");
        // The room belongs to both of them.
        let (start, end) = (2 * pixels('/'), 2 * pixels('/') + 2 * pixels(' '));
        let between = (start + end) as f32 / 2.0;
        assert!((placed[1].to - between).abs() <= 1.0 && placed[1].to == placed[2].from, "{placed:?}, {between}");
    }

    #[test]
    fn nothing_is_behind_the_end_of_a_line() {
        let strip = drawn(&[".".repeat(60).as_str(); HEIGHT]);
        let seen = [("稱", 3), (".", 7), (".", 8)].map(|(text, step)| Seen { text, first: step, last: step });
        let placed = Strip { seen: &seen, step: STEP, width: 50.0, height: 48.0, ink: &Ink::of(&strip) }.letters();
        assert!(placed.iter().all(|placed| placed.from <= placed.to && placed.to <= 50.0), "{placed:?}");
    }

    #[test]
    fn a_line_may_begin_behind_a_symbol() {
        let strip = drawn(&[".".repeat(200).as_str(); HEIGHT]);
        let seen = [Seen { text: "a", first: 10, last: 10 }, Seen { text: "b", first: 13, last: 13 }];
        let ink = Ink::of(&strip);
        let placed = Strip { seen: &seen, step: STEP, width: 200.0, height: 48.0, ink: &ink }.letters();
        assert!(placed[0].from > 60.0 && placed[0].from < 84.0, "{placed:?}");
        assert!(placed[1].to > 108.0 && placed[1].to < 140.0, "{placed:?}");
    }
}
