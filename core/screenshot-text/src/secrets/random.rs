//! Long strings that no person has thought up.

use std::ops::Range;

use super::label;
use super::text::Text;

/// What announces a hash that anybody may know.
const HASHES: &[&str] =
    &["commit", "tree", "blob", "parent", "revision", "checksum", "digest", "md5", "sha", "sha1", "sha256"];

/// Shorter strings could be anything.
const SHORTEST: usize = 20;

/// Hashes in hexadecimal digits need to be longer, because the identifiers of all kinds of things look like them.
const SHORTEST_HASH: usize = 32;

/// Bits per letter. Repetitions have less.
const LEAST_ENTROPY: f64 = 3.0;

pub(super) fn find(text: &Text) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut index = 0;
    while index < text.len() {
        let end = text.end(index, text.len(), is_key_letter);
        let word = text.slice(index..end);
        if word.len() >= SHORTEST && !is_hash(text, index) {
            if has_parts(word) {
                found.extend(parts(text, index..end));
            } else if is_random(word) {
                found.push(index..end);
            }
        }
        index = end.max(index + 1);
    }
    found
}

/// Whether slashes separate names here, instead of being letters of Base64, or something is assigned to a name.
fn has_parts(word: &[char]) -> bool {
    let is_name = |part: &[char]| part.len() > 2 && part.iter().all(char::is_ascii_lowercase);
    let is_path = word.contains(&'/') && word.split(|&letter| letter == '/').any(is_name);
    is_path || word.windows(2).any(|pair| pair[0] == '=' && pair[1] != '=')
}

/// The random ones among the parts.
fn parts(text: &Text, range: Range<usize>) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    let mut start = range.start;
    for part in text.slice(range).split(|&letter| letter == '/' || letter == '=') {
        if is_random(part) && !is_hash(text, start) {
            found.push(start..start + part.len());
        }
        start += part.len() + 1;
    }
    found
}

/// Letters of Base64 in both of its forms, and with them those of most keys.
pub(super) fn is_key_letter(letter: char) -> bool {
    letter.is_ascii_alphanumeric() || "+/=_-".contains(letter)
}

fn is_hash(text: &Text, index: usize) -> bool {
    // Such as `sha512-…`.
    let has_name = text.has(index, "sha") && text.get(index + 3).is_some_and(|letter| letter.is_ascii_digit());
    has_name || label::ends_with(&label::before(text, index), HASHES)
}

fn is_random(letters: &[char]) -> bool {
    let letters = letters.strip_prefix(&['0', 'x']).unwrap_or(letters);
    if letters.len() < SHORTEST || is_identifier(letters) || entropy(letters) < LEAST_ENTROPY {
        return false;
    }
    let count = |test: fn(&char) -> bool| letters.iter().filter(|letter| test(letter)).count();
    let words = count(char::is_ascii_alphanumeric);
    if count(char::is_ascii_digit) < 2 {
        return false;
    }
    let is_mixed = count(char::is_ascii_lowercase) > 0 && count(char::is_ascii_uppercase) > 0;
    if !is_mixed && count(char::is_ascii_hexdigit) == words {
        return words >= SHORTEST_HASH && count(char::is_ascii_alphabetic) > 2;
    }
    // Names have long stretches of the same kind of letter, even when they are put together from words and numbers.
    100 * changes(letters) >= words * if is_mixed { 42 } else { 25 }
}

/// Whether these are 32 hexadecimal digits in the groups of a UUID.
fn is_identifier(letters: &[char]) -> bool {
    letters.len() == 36
        && letters.iter().enumerate().all(|(index, letter)| match index {
            8 | 13 | 18 | 23 => *letter == '-',
            _ => letter.is_ascii_hexdigit(),
        })
}

/// How often a small letter, a capital one or a digit is followed by one of another kind.
fn changes(letters: &[char]) -> usize {
    let kind = |letter: char| match letter {
        'a'..='z' => 1,
        'A'..='Z' => 2,
        '0'..='9' => 3,
        _ => 0,
    };
    let pairs = letters.windows(2).map(|pair| (kind(pair[0]), kind(pair[1])));
    pairs.filter(|(kind, next)| *kind != 0 && *next != 0 && kind != next).count()
}

/// How many bits each letter takes on average, going by how often the different ones occur. All of them are ASCII.
fn entropy(letters: &[char]) -> f64 {
    let mut counts = [0_u32; 128];
    for &letter in letters {
        counts[letter as usize & 127] += 1;
    }
    let share = |count: u32| f64::from(count) / letters.len() as f64;
    counts.into_iter().filter(|&count| count > 0).map(|count| -share(count) * share(count).log2()).sum()
}
