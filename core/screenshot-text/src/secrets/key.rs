//! Keys of services, and everything else that opens something.

use std::ops::Range;

use super::text::Text;
use super::{pair, random};

/// How the keys of well-known services begin, and how many letters follow at least.
pub(super) const PREFIXES: &[(&str, usize)] = &[
    ("sk-", 16),
    ("sk_live_", 10),
    ("sk_test_", 10),
    ("rk_live_", 10),
    ("rk_test_", 10),
    ("whsec_", 10),
    ("ghp_", 16),
    ("gho_", 16),
    ("ghu_", 16),
    ("ghs_", 16),
    ("ghr_", 16),
    ("github_pat_", 16),
    ("glpat-", 12),
    ("gldt-", 12),
    ("glrt-", 12),
    ("AKIA", 12),
    ("ASIA", 16),
    ("AIza", 20),
    ("ya29.", 16),
    ("GOCSPX-", 12),
    ("xoxb-", 10),
    ("xoxp-", 10),
    ("xoxa-", 10),
    ("xoxr-", 10),
    ("xoxs-", 10),
    ("xapp-", 10),
    ("npm_", 20),
    ("pypi-", 20),
    ("hf_", 16),
    ("gsk_", 16),
    ("xai-", 16),
    ("pplx-", 16),
    ("r8_", 16),
    ("dop_v1_", 16),
    ("SG.", 20),
    ("shpat_", 16),
    ("shpss_", 16),
    ("sq0atp-", 12),
    ("sq0csp-", 12),
    ("lin_api_", 16),
    ("ntn_", 16),
    ("sbp_", 16),
    ("tskey-", 12),
    ("hvs.", 16),
    ("AGE-SECRET-KEY-", 16),
];

/// How far a key, a token and a line of an encoded key reach at most.
const LONGEST_KEY: usize = 512;
const LONGEST_TOKEN: usize = 2048;
const LONGEST_LINE: usize = 1024;

pub(super) fn find(text: &Text) -> Vec<Range<usize>> {
    let starts = (0..text.len()).filter(|&index| !text.before(index).is_some_and(is_word));
    let mut found: Vec<Range<usize>> = starts.clone().filter_map(|index| known(text, index)).collect();
    found.extend(starts.filter_map(|index| token(text, index)));
    found.extend(blocks(text));
    found.extend(addresses(text));
    found.extend(pair::find(text));
    found.extend(random::find(text));
    found
}

fn is_word(letter: char) -> bool {
    letter.is_ascii_alphanumeric() || letter == '_'
}

/// A key that begins like those of a well-known service.
fn known(text: &Text, index: usize) -> Option<Range<usize>> {
    let (prefix, least) = PREFIXES.iter().find(|(prefix, _)| text.has(index, prefix))?;
    let start = index + prefix.len();
    let end = text.end(start, LONGEST_KEY, |letter| is_word(letter) || ".-".contains(letter));
    let end = text.start(end, end - start, |letter| letter == '.');
    // Names that people have thought up rarely have digits, keys nearly always.
    let has_digits = text.slice(start..end).iter().any(char::is_ascii_digit) || *prefix == "AKIA";
    (end - start >= *least && has_digits).then_some(index..end)
}

/// A JSON web token: parts in Base64 with dots between them, the first of which begins with a brace and a quote.
fn token(text: &Text, index: usize) -> Option<Range<usize>> {
    if !text.has(index, "eyJ") {
        return None;
    }
    let end = text.end(index, LONGEST_TOKEN, |letter| random::is_key_letter(letter) || letter == '.');
    let end = text.start(end, end - index, |letter| letter == '.');
    (end - index >= 24 && text.slice(index..end).contains(&'.')).then_some(index..end)
}

/// Private keys in PEM form, from the line that begins them to the one that ends them, or as far as they can be seen.
fn blocks(text: &Text) -> Vec<Range<usize>> {
    let mut found: Vec<Range<usize>> = Vec::new();
    for index in 0..text.len() {
        let is_new = found.last().is_none_or(|last| last.end <= index);
        if !is_new || !text.has(index, "BEGIN ") || text.before(index) != Some('-') {
            continue;
        }
        let mut end = text.end(index, LONGEST_LINE, |letter| letter != '\n');
        if !text.string(index..end).contains("PRIVATE KEY") {
            continue;
        }
        while end < text.len() {
            let next = text.end(end + 1, LONGEST_LINE, |letter| letter != '\n');
            let line = text.string(end + 1..next);
            let is_last = line.contains("-END ");
            // Between them are lines of Base64, and before those perhaps a few such as `Proc-Type: 4,ENCRYPTED`.
            let is_inside = line.contains(": ") || line.trim().chars().all(random::is_key_letter);
            if is_last || is_inside {
                end = next;
            }
            if is_last || !is_inside || next == text.len() {
                break;
            }
        }
        let start = text.start(index, 16, |letter| letter == '-');
        found.push(start..end);
    }
    found
}

/// Passwords in the addresses of servers, such as in `scheme://name:password@host`.
fn addresses(text: &Text) -> Vec<Range<usize>> {
    let mut found = Vec::new();
    for index in (0..text.len()).filter(|&index| text.has(index, "://")) {
        let start = index + 3;
        let end = text.end(start, 256, |letter| !letter.is_whitespace() && !"/@".contains(letter));
        let colon = text.slice(start..end).iter().position(|&letter| letter == ':');
        if let Some(colon) = colon
            && text.get(end) == Some('@')
            && start + colon + 1 < end
        {
            found.push(start + colon + 1..end);
        }
    }
    found
}
