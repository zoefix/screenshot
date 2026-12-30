//! E-mail addresses.

use std::ops::Range;

use super::text::Text;

/// The greatest lengths of the two parts of an address.
const LONGEST_NAME: usize = 64;
const LONGEST_DOMAIN: usize = 253;

/// What follows the last dot in the name of a picture, such as `icon@2x.png`.
const PICTURES: [&str; 7] = ["png", "jpg", "jpeg", "gif", "webp", "svg", "pdf"];

pub(super) fn find(text: &Text) -> Vec<Range<usize>> {
    (0..text.len()).filter(|&index| text.get(index) == Some('@')).filter_map(|at| address(text, at)).collect()
}

/// The address around an at sign.
fn address(text: &Text, at: usize) -> Option<Range<usize>> {
    let start = text.start(at, LONGEST_NAME, |letter| is_latin(letter) || "._%+-".contains(letter));
    let start = text.end(start, at - start, |letter| !is_latin(letter));
    let mut end = text.end(at + 1, LONGEST_DOMAIN, |letter| is_latin(letter) || ".-".contains(letter));
    while text.before(end).is_some_and(|letter| ".-".contains(letter)) {
        end -= 1;
    }
    // The user in the address of a server, such as in `git@host:path` and `ssh://git@host`, is nobody's name.
    let has_path = text.get(end) == Some(':')
        && text.get(end + 1).is_some_and(|letter| letter.is_ascii_alphanumeric() || "/~".contains(letter));
    let is_server = has_path || text.slice(0..start).ends_with(&['/', '/']);
    let is_address = start < at && at + 1 < end && !is_server && is_domain(&text.string(at + 1..end));
    is_address.then_some(start..end)
}

fn is_domain(domain: &str) -> bool {
    let labels: Vec<&str> = domain.split('.').collect();
    let last = labels[labels.len() - 1].to_lowercase();
    let is_top_level = last.starts_with("xn--") || (last.chars().count() > 1 && last.chars().all(char::is_alphabetic));
    labels.len() > 1 && !labels.contains(&"") && is_top_level && !PICTURES.contains(&last.as_str())
}

fn is_latin(letter: char) -> bool {
    letter.is_ascii_alphanumeric() || ('\u{C0}'..='\u{24F}').contains(&letter)
}
