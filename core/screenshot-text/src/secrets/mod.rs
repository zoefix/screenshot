//! Parts of a text that should not leave the computer by accident.
//!
//! Every search looks at a limited number of letters around each place, so the time grows only with the length of the
//! text, whatever is in it.

mod card;
mod digits;
mod email;
mod key;
mod label;
mod pair;
mod phone;
mod random;
#[cfg(test)]
mod tests;
mod text;

use std::ops::Range;

use text::Text;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SecretKind {
    Email,
    Phone,
    Card,
    /// A password, an access key or any other text that opens something.
    Key,
}

/// Where a secret is, in UTF-16 units. Its text is not a part of this on purpose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SecretSpan {
    pub kind: SecretKind,
    pub start: u32,
    pub end: u32,
}

/// Finds e-mail addresses, phone numbers, card numbers and keys, in the order of the text. For keys and cards it rather
/// finds too much than too little. Lines are separated by line feeds.
pub fn find_secrets(text: &str) -> Vec<SecretSpan> {
    let text = Text::new(text);
    let mut is_taken = vec![false; text.len()];
    let mut spans = Vec::new();
    // What comes first here wins where two of them overlap.
    for (kind, ranges) in [
        (SecretKind::Key, key::find(&text)),
        (SecretKind::Card, card::find(&text)),
        (SecretKind::Email, email::find(&text)),
        (SecretKind::Phone, phone::find(&text)),
    ] {
        for range in united(ranges) {
            if !is_taken[range.clone()].contains(&true) {
                is_taken[range.clone()].fill(true);
                spans.push(SecretSpan { kind, start: text.place(range.start), end: text.place(range.end) });
            }
        }
    }
    spans.sort_by_key(|span| span.start);
    spans
}

/// Puts ranges together that overlap.
fn united(mut ranges: Vec<Range<usize>>) -> Vec<Range<usize>> {
    ranges.sort_by_key(|range| (range.start, range.end));
    let mut result: Vec<Range<usize>> = Vec::new();
    for range in ranges {
        match result.last_mut() {
            Some(last) if range.start < last.end => last.end = last.end.max(range.end),
            _ => result.push(range),
        }
    }
    result
}
