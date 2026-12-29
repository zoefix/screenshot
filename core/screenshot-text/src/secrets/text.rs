//! A text to search in, letter by letter.

use std::ops::Range;

/// Letters as an English keyboard has them, wide ones included, and where each of them is in UTF-16 units.
pub(super) struct Text {
    letters: Vec<char>,
    places: Vec<u32>,
}

impl Text {
    pub(super) fn new(text: &str) -> Self {
        let mut place = 0;
        let mut places = vec![0];
        for letter in text.chars() {
            place += letter.len_utf16() as u32;
            places.push(place);
        }
        Self { letters: text.chars().map(simplified).collect(), places }
    }

    pub(super) fn len(&self) -> usize {
        self.letters.len()
    }

    /// The place of a letter in UTF-16 units, or that of the end.
    pub(super) fn place(&self, index: usize) -> u32 {
        self.places[index]
    }

    pub(super) fn get(&self, index: usize) -> Option<char> {
        self.letters.get(index).copied()
    }

    pub(super) fn before(&self, index: usize) -> Option<char> {
        self.get(index.checked_sub(1)?)
    }

    pub(super) fn slice(&self, range: Range<usize>) -> &[char] {
        &self.letters[range]
    }

    pub(super) fn string(&self, range: Range<usize>) -> String {
        self.letters[range].iter().collect()
    }

    /// Whether `word` is at this place, letter by letter.
    pub(super) fn has(&self, index: usize, word: &str) -> bool {
        self.letters.get(index..).is_some_and(|rest| {
            let mut rest = rest.iter();
            word.chars().all(|letter| rest.next() == Some(&letter))
        })
    }

    /// Where the letters end that fit, from `start` on and at most `limit` of them.
    pub(super) fn end(&self, start: usize, limit: usize, fits: impl Fn(char) -> bool) -> usize {
        start + self.letters[start..].iter().take(limit).take_while(|&&letter| fits(letter)).count()
    }

    /// Where the letters start that fit, before `end` and at most `limit` of them.
    pub(super) fn start(&self, end: usize, limit: usize, fits: impl Fn(char) -> bool) -> usize {
        end - self.letters[..end].iter().rev().take(limit).take_while(|&&letter| fits(letter)).count()
    }
}

fn simplified(letter: char) -> char {
    match letter {
        '\u{FF01}'..='\u{FF5E}' => char::from_u32(u32::from(letter) - 0xFEE0).unwrap_or(letter),
        '\u{A0}' | '\u{2002}'..='\u{200A}' | '\u{202F}' | '\u{3000}' => ' ',
        '\u{2010}'..='\u{2015}' | '\u{2212}' | '\u{FE63}' => '-',
        _ => letter,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_letters_comparable() {
        let text = Text::new("Ａ：１２　–−b");
        assert_eq!(text.string(0..text.len()), "A:12 --b");
        assert!(text.has(2, "12 -") && !text.has(2, "13") && !text.has(7, "bc") && !text.has(99, "a"));
    }

    #[test]
    fn counts_in_utf16_units() {
        let text = Text::new("a😀字b");
        assert_eq!((0..=text.len()).map(|index| text.place(index)).collect::<Vec<_>>(), [0, 1, 3, 4, 5]);
    }

    #[test]
    fn finds_the_ends_of_a_run() {
        let text = Text::new("ab123cd");
        let is_digit = |letter: char| letter.is_ascii_digit();
        assert_eq!((text.end(2, 9, is_digit), text.end(2, 2, is_digit), text.end(7, 9, is_digit)), (5, 4, 7));
        assert_eq!((text.start(5, 9, is_digit), text.start(5, 1, is_digit), text.start(0, 9, is_digit)), (2, 4, 0));
        assert_eq!((text.before(0), text.before(1), text.get(7)), (None, Some('a'), None));
    }
}
