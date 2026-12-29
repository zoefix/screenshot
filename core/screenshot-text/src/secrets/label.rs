//! Words in front of a number that say what it is.

use super::text::Text;

const LONGEST: usize = 32;

/// The words before a place on the same line, in lowercase and without what separates them from it.
pub(super) fn before(text: &Text, index: usize) -> String {
    let start = text.start(index, LONGEST, |letter| letter != '\n');
    let words = text.string(start..index).to_lowercase();
    words.trim_end_matches(|letter: char| !letter.is_alphanumeric()).to_owned()
}

/// Whether a label ends with one of these words, and not with a longer one that only ends alike.
pub(super) fn ends_with(label: &str, words: &[&str]) -> bool {
    words.iter().any(|word| {
        let rest = label.strip_suffix(word);
        rest.is_some_and(|rest| !word.is_ascii() || !rest.ends_with(|letter: char| letter.is_ascii_alphabetic()))
    })
}
