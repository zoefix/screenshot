//! Windows has dictionaries for Chinese and Japanese.

use std::ops::Range;

use windows::Data::Text::WordsSegmenter;
use windows::core::HSTRING;

use super::{Rules, Words};
use crate::letters::Kind;

/// Everything else goes by the rules, and so does everything when the system does not help.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemWords;

impl Words for SystemWords {
    fn around(&self, text: &str, at: usize) -> Range<usize> {
        found(text, at).unwrap_or_else(|| Rules.around(text, at))
    }
}

fn found(text: &str, at: usize) -> Option<Range<usize>> {
    let letter = text.get(at..)?.chars().next()?;
    let is_kana = |letter: char| matches!(Kind::of(letter), Kind::Hiragana | Kind::Katakana);
    if Kind::of(letter) != Kind::Ideograph && !is_kana(letter) {
        return None;
    }
    // Each of the two kinds of Chinese has words of its own.
    let languages: &[&str] = if text.contains(is_kana) { &["ja"] } else { &["zh-Hant", "zh-Hans"] };
    let place = text[..at].encode_utf16().count();
    let (words, start) = (HSTRING::from(text), u32::try_from(place).ok()?);
    let word = |language: &&str| {
        let segmenter = WordsSegmenter::CreateWithLanguage(&HSTRING::from(*language)).ok()?;
        let segment = segmenter.GetTokenAt(&words, start).ok()?.SourceTextSegment().ok()?;
        Some(segment.StartPosition as usize..segment.StartPosition as usize + segment.Length as usize)
    };
    // What a dictionary does not know falls apart into single characters.
    let word = languages.iter().filter_map(word).filter(|word| word.contains(&place)).max_by_key(|word| word.len())?;
    Some(bytes(text, word.start)?..bytes(text, word.end)?)
}

/// The place in bytes of one in UTF-16 units, if there is a letter or the end.
fn bytes(text: &str, units: usize) -> Option<usize> {
    let mut left = units;
    for (place, letter) in text.char_indices() {
        if left == 0 {
            return Some(place);
        }
        left = left.checked_sub(letter.len_utf16())?;
    }
    (left == 0).then_some(text.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_in_bytes() {
        let text = "a😀好";
        assert_eq!(
            [0, 1, 2, 3, 4, 5].map(|units| bytes(text, units)),
            [Some(0), Some(1), None, Some(5), Some(8), None]
        );
    }

    /// The dictionaries are part of every Windows, but servers may lack them. Whatever comes back has to be a word of
    /// the text with the letter in it.
    #[test]
    fn finds_words_in_chinese_and_japanese() {
        for (text, letter) in [("把圖片的背景換成透明", '景'), ("画像の文字をコピーする", '字'), ("plain words", 'w')]
        {
            let at = text.find(letter).unwrap();
            let word = &text[SystemWords.around(text, at)];
            println!("{word}");
            assert!(word.contains(letter) && word.chars().count() < text.chars().count());
        }
    }
}
