//! Bullets and numbers in front of the items of a list.

use crate::letters;

const BULLETS: &str = "•‣◦▪▫●○■□◆◇✓✔☑☐✗✘➤►▶·∙⁃①②③④⑤⑥⑦⑧⑨⑩⑪⑫⑬⑭⑮⑯⑰⑱⑲⑳";

/// These mark an item only when a space follows.
const DASHES: &str = "-–—*+";

/// The length of the mark in front of an item, in bytes and with the space after it. None when the text is no item.
pub(super) fn length(text: &str) -> Option<usize> {
    let (mark, rest) = text.split_at(mark(text)?);
    let item = rest.trim_start();
    // Chinese and Japanese go on right after the mark, and some marks bring their own space.
    let needs_space = mark.ends_with(|letter: char| letter.is_ascii() || DASHES.contains(letter))
        && !item.starts_with(letters::is_ideographic);
    let is_apart = item.len() < rest.len();
    (!item.is_empty() && (is_apart || !needs_space)).then(|| text.len() - item.len())
}

/// Whether a text is nothing but a bullet or a number, whose item comes next.
pub(super) fn is_alone(text: &str) -> bool {
    mark(text) == Some(text.len())
}

/// The length of what could be a bullet or a number, whatever follows it.
fn mark(text: &str) -> Option<usize> {
    let first = text.chars().next()?;
    if BULLETS.contains(first) || DASHES.contains(first) {
        return Some(first.len_utf8());
    }
    let inner = text.strip_prefix(['(', '（']).unwrap_or(text);
    let (number, rest) = inner.split_at(inner.find(['.', ')', '）', '、', '．'])?);
    let close = rest.chars().next()?;
    let is_enclosed = inner.len() < text.len();
    let fits = if number.is_ascii() {
        let is_number = (1..=3).contains(&number.len()) && number.bytes().all(|byte| byte.is_ascii_digit());
        let is_letter = number.len() == 1 && number.bytes().all(|byte| byte.is_ascii_alphabetic());
        is_number || is_letter
    } else {
        number.chars().count() <= 3 && number.chars().all(|letter| "一二三四五六七八九十".contains(letter))
    };
    let closes = !is_enclosed || matches!(close, ')' | '）');
    (fits && closes).then(|| text.len() - rest.len() + close.len_utf8())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_mark_of_an_item() {
        for (text, mark) in [
            ("• First", "• "),
            ("•First", "•"),
            ("- First", "- "),
            ("1. First", "1. "),
            ("12) First", "12) "),
            ("(3) First", "(3) "),
            ("a) First", "a) "),
            ("1.安裝", "1."),
            ("1、安裝", "1、"),
            ("一、安裝", "一、"),
            ("（二）安裝", "（二）"),
            ("① 安裝", "① "),
        ] {
            assert_eq!(length(text), Some(mark.len()), "{text}");
        }
    }

    #[test]
    fn a_sentence_is_no_item() {
        for text in ["", "•", "1.", "-5", "1.5 GB", "2026. The end", "First. Second", "e.g. this", "一般、常用"]
        {
            assert_eq!(length(text), None, "{text}");
        }
    }

    #[test]
    fn knows_a_mark_without_its_item() {
        assert!(["•", "1.", "(2)", "-", "三、"].into_iter().all(is_alone));
        assert!(!["1", "• a", "一", "ok.", ""].into_iter().any(is_alone));
    }
}
