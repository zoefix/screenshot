//! Numbers of credit cards and the like.

use std::ops::Range;

use super::digits::{self, Number};
use super::label;
use super::text::Text;

const LABELS: &[&str] =
    &["card", "card number", "card no", "卡號", "卡号", "信用卡", "カード", "カード番号", "카드번호"];

pub(super) fn find(text: &Text) -> Vec<Range<usize>> {
    digits::find(text, |number| rank(text, number))
}

/// The usual four groups of four come before anything longer that could be read as a card.
fn rank(text: &Text, number: &Number<'_>) -> usize {
    let (digits, lengths) = (number.digits(), number.lengths());
    let is_grouped = match lengths.as_slice() {
        [_] => true,
        [4..=6, middle @ .., 1..=13] => middle.iter().all(|&length| length > 2),
        _ => false,
    };
    let is_plain = number.separators().chars().all(|letter| " -".contains(letter));
    let fits = (13..=19).contains(&digits.len()) && is_grouped && is_plain && !is_inside(text, &number.range());
    if !fits || !(is_card(&digits) || label::ends_with(&label::before(text, number.range().start), LABELS)) {
        return 0;
    }
    if lengths == [4, 4, 4, 4] { usize::MAX } else { digits.len() }
}

/// Whether the number is a part of a longer word.
fn is_inside(text: &Text, range: &Range<usize>) -> bool {
    let is_word = |letter: char| letter.is_ascii_alphanumeric() || letter == '_';
    let after = match text.get(range.end) {
        Some('-') => text.get(range.end + 1).is_some_and(is_word),
        after => after.is_some_and(is_word),
    };
    after || text.before(range.start).is_some_and(|letter| is_word(letter) || letter == '-')
}

/// Whether the last digit is the one that the others lead to (the Luhn algorithm).
fn is_card(digits: &str) -> bool {
    let sum: u32 = digits
        .bytes()
        .rev()
        .enumerate()
        .map(|(index, byte)| {
            let digit = u32::from(byte - b'0') * if index % 2 == 1 { 2 } else { 1 };
            digit / 10 + digit % 10
        })
        .sum();
    sum.is_multiple_of(10) && !digits.starts_with(['0', '1'])
}
