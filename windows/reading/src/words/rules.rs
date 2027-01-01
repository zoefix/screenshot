//! Words by the kinds of their letters. This works everywhere, but without a dictionary it can only guess in Chinese
//! and Japanese.

use std::ops::Range;

use super::Words;
use crate::letters::Kind;

/// So common, and so rarely a part of something longer, that words end before them.
const PARTICLES: &str = "的了和與与或把被是在也就都很嗎吗呢吧";

#[derive(Debug, Clone, Copy, Default)]
pub struct Rules;

impl Words for Rules {
    fn around(&self, text: &str, at: usize) -> Range<usize> {
        let letters: Vec<(usize, char)> = text.char_indices().collect();
        let Some(index) = letters.iter().rposition(|&(place, _)| place <= at) else { return 0..0 };
        let belongs = |&other: &usize| is_alike(&letters, index, other);
        let start = (0..index).rev().take_while(belongs).last().unwrap_or(index);
        let end = (index + 1..letters.len()).take_while(belongs).last().unwrap_or(index) + 1;
        let word = if Kind::of(letters[index].1) == Kind::Ideograph { part(start..end, index) } else { start..end };
        let place = |index: usize| letters.get(index).map_or(text.len(), |&(place, _)| place);
        place(word.start)..place(word.end)
    }
}

/// Whether a word with the one letter goes on with the other.
fn is_alike(letters: &[(usize, char)], index: usize, other: usize) -> bool {
    let (letter, next) = (letters[index].1, letters[other].1);
    match Kind::of(letter) {
        Kind::Sign => false,
        Kind::Spaced if is_joint(letters, other) => true,
        Kind::Ideograph if PARTICLES.contains([letter, next]) => false,
        kind => Kind::of(next) == kind,
    }
}

/// An apostrophe inside of a word, or a point inside of a number.
fn is_joint(letters: &[(usize, char)], index: usize) -> bool {
    let beside = |index: Option<usize>| index.and_then(|index| letters.get(index)).map_or(' ', |&(_, letter)| letter);
    let (before, after) = (beside(index.checked_sub(1)), beside(index.checked_add(1)));
    match letters[index].1 {
        '\'' | '’' => before.is_alphabetic() && after.is_alphabetic(),
        '.' | ',' => before.is_ascii_digit() && after.is_ascii_digit(),
        _ => false,
    }
}

/// Most words have two characters. Of an odd number of them the last three stay together.
fn part(run: Range<usize>, index: usize) -> Range<usize> {
    let pairs = run.len() / 2;
    if pairs < 2 {
        return run;
    }
    let pair = ((index - run.start) / 2).min(pairs - 1);
    let start = run.start + 2 * pair;
    start..if pair + 1 == pairs { run.end } else { start + 2 }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The word at the first place of a letter.
    fn word(text: &'static str, letter: char) -> &'static str {
        &text[Rules.around(text, text.find(letter).unwrap())]
    }

    #[test]
    fn words_end_at_spaces_and_signs() {
        let text = "Don't  pay 1,234.50 (a_b), ok";
        for (letter, expected) in
            [('n', "Don't"), (' ', "  "), ('4', "1,234.50"), ('(', "("), ('_', "a_b"), ('k', "ok")]
        {
            assert_eq!(word(text, letter), expected);
        }
        // The end counts as the last letter.
        assert_eq!(&text[Rules.around(text, text.len())], "ok");
        assert_eq!(Rules.around("", 0), 0..0);
    }

    #[test]
    fn guesses_words_without_spaces() {
        let chinese = "把圖片的背景換成透明，存到資料夾";
        for (letter, expected) in [
            ('把', "把"),
            ('片', "圖片"),
            ('的', "的"),
            ('景', "背景"),
            ('成', "換成"),
            ('明', "透明"),
            ('料', "資料夾"),
        ] {
            assert_eq!(word(chinese, letter), expected);
        }
        let japanese = "テキストをコピーする";
        for (letter, expected) in [('ス', "テキスト"), ('を', "を"), ('ー', "コピー"), ('る', "する")] {
            assert_eq!(word(japanese, letter), expected);
        }
    }
}
