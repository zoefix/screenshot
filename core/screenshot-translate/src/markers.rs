//! Markers such as ⟦1⟧. They stand for what no translation may change.

use std::iter;

use crate::letters::digit;

const OPEN: char = '⟦';
const CLOSE: char = '⟧';

/// A part of a text with markers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Piece<'a> {
    Text(&'a str),
    /// The number of a marker.
    Marker(usize),
    /// A bracket without a marker.
    Stray,
}

pub(crate) fn is_bracket(letter: char) -> bool {
    letter == OPEN || letter == CLOSE
}

pub(crate) fn marker(number: usize) -> String {
    format!("{OPEN}{number}{CLOSE}")
}

/// Puts what `prepare` has kept back into a translation. There is none if a marker is missing, doubled or new.
pub fn restore(text: &str, kept: &[String]) -> Option<String> {
    let mut restored = String::with_capacity(text.len());
    let mut open: Vec<Option<&String>> = kept.iter().map(Some).collect();
    for piece in pieces(text) {
        match piece {
            Piece::Text(text) => restored.push_str(text),
            Piece::Marker(number) => restored.push_str(open.get_mut(number.checked_sub(1)?)?.take()?),
            Piece::Stray => return None,
        }
    }
    open.iter().all(Option::is_none).then_some(restored)
}

pub(crate) fn pieces(text: &str) -> impl Iterator<Item = Piece<'_>> {
    let mut rest = text;
    iter::from_fn(move || {
        let first = rest.chars().next()?;
        if !is_bracket(first) {
            let (piece, others) = rest.split_at(rest.find(is_bracket).unwrap_or(rest.len()));
            rest = others;
            return Some(Piece::Text(piece));
        }
        rest = &rest[first.len_utf8()..];
        if first == OPEN
            && let Some((number, others)) = number(rest)
        {
            rest = others;
            return Some(Piece::Marker(number));
        }
        Some(Piece::Stray)
    })
}

/// Reads the rest of a marker. Some engines put spaces into it or write the number with the digits of the language.
fn number(text: &str) -> Option<(usize, &str)> {
    let mut number: Option<usize> = None;
    for (index, letter) in text.char_indices() {
        if letter == CLOSE {
            return Some((number?, &text[index + letter.len_utf8()..]));
        }
        match digit(letter) {
            Some(digit) => number = Some(number.unwrap_or(0).checked_mul(10)?.checked_add(digit as usize)?),
            None if letter.is_whitespace() => {}
            None => return None,
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn restored(text: &str) -> Option<String> {
        restore(text, &["⌘C".to_owned(), "example.com".to_owned()])
    }

    #[test]
    fn puts_everything_back() {
        assert_eq!(restored("在 ⟦2⟧ 按 ⟦1⟧。").as_deref(), Some("在 example.com 按 ⌘C。"));
        assert_eq!(restored("⟦1⟧⟦2⟧").as_deref(), Some("⌘Cexample.com"));
        assert_eq!(restore("沒有", &[]).as_deref(), Some("沒有"));
        assert_eq!(restore("", &[]).as_deref(), Some(""));
    }

    #[test]
    fn reads_markers_the_way_some_engines_write_them() {
        for text in ["⟦ 1 ⟧ ⟦2⟧", "⟦１⟧ ⟦\u{A0}２⟧", "⟦١⟧ ⟦٢⟧", "⟦01⟧ ⟦2⟧"] {
            assert_eq!(restored(text).as_deref(), Some("⌘C example.com"), "{text}");
        }
    }

    #[test]
    fn every_marker_has_to_be_there_once() {
        for text in [
            "",
            "⟦1⟧",
            "⟦1⟧ ⟦1⟧ ⟦2⟧",
            "⟦1⟧ ⟦2⟧ ⟦3⟧",
            "⟦0⟧ ⟦1⟧ ⟦2⟧",
            "⟦1⟧ ⟦2⟧ ⟦",
            "⟦1⟧ ⟦2⟧ ⟧",
            "⟦1⟧ ⟦2⟧ ⟦⟧",
            "⟦1⟧ ⟦2",
            "⟦1⟧ ⟦a2⟧",
            "⟦⟦1⟧⟧ ⟦2⟧",
            "[1] [2]",
            "⟦1⟧ ⟦99999999999999999999999999⟧",
        ] {
            assert_eq!(restored(text), None, "{text}");
        }
        assert_eq!(restore("⟦1⟧", &[]), None);
    }

    #[test]
    fn what_comes_back_is_not_read_again() {
        assert_eq!(restore("⟦1⟧", &["⟦1⟧ ⟧".to_owned()]).as_deref(), Some("⟦1⟧ ⟧"));
    }
}
