//! The text of several lines, the way a person would type it.

use super::EDGE;
use super::strip::Strip;
use crate::letters;

/// Words that keep the hyphen after them. Any other one is there only because the page has broken a word.
const HYPHENATED: [&str; 24] = [
    "all", "built", "cross", "dark", "end", "first", "full", "half", "hard", "high", "left", "light", "long", "low",
    "open", "peer", "read", "real", "right", "second", "self", "short", "user", "well",
];

/// The widest indentation of a listing, in letters.
const DEEPEST: f64 = 200.0;

/// Whether the writer of these lines puts a space between Chinese or Japanese and Latin letters.
pub(super) fn has_gaps(strips: &[Strip]) -> bool {
    let is_kana = |letter: char| matches!(letter, 'ぁ'..='ヺ');
    let (mut apart, mut together, mut has_kana) = (0, 0, false);
    for strip in strips {
        let letters: Vec<char> = strip.text.chars().collect();
        has_kana |= letters.iter().any(|&letter| is_kana(letter));
        together += letters.windows(2).filter(|pair| is_mixed(pair[0], pair[1])).count();
        apart += letters.windows(3).filter(|three| three[1] == ' ' && is_mixed(three[0], three[2])).count();
    }
    // Japanese is written without them.
    if apart == together { !has_kana } else { apart > together }
}

/// Whether one letter is Chinese or Japanese and the other one Latin or a digit. Punctuation is neither.
fn is_mixed(letter: char, next: char) -> bool {
    let (dense, other) = if letters::is_ideographic(letter) { (letter, next) } else { (next, letter) };
    let is_latin = !letters::is_unspaced(other) && !letters::is_hangul(other);
    is_latin && letters::is_ideographic(dense) && dense.is_alphanumeric() && other.is_alphanumeric()
}

/// Joins the lines of a paragraph.
pub(super) fn paragraph(strips: &[Strip], has_gaps: bool) -> String {
    let edge = strips.iter().map(|strip| strip.end).fold(f64::NEG_INFINITY, f64::max);
    // Many pages break Korean inside of words. A line with room for another syllable shows that this one does not.
    let has_whole_words = strips.windows(2).any(|pair| {
        let (line, next) = (&pair[0], &pair[1]);
        let is_korean = line.text.ends_with(letters::is_hangul) && next.text.starts_with(letters::is_hangul);
        is_korean && edge - line.end >= 1.2 * line.size
    });
    let mut text = String::new();
    for strip in strips {
        append(&mut text, &strip.text, has_gaps, has_whole_words);
    }
    text
}

/// Adds the next line, with what belongs in the place of the break.
fn append(text: &mut String, line: &str, has_gaps: bool, has_whole_words: bool) {
    if let (Some(last), Some(first)) = (text.chars().next_back(), line.chars().next()) {
        if let Some(length) = without_hyphen(text, first) {
            text.truncate(length);
        } else if needs_space(text, last, first, has_gaps, has_whole_words) {
            text.push(' ');
        }
    }
    text.push_str(line);
}

/// The length of the text without the hyphen at its end, or with it when it belongs to the word. None without a hyphen.
fn without_hyphen(text: &str, next: char) -> Option<usize> {
    let word = text.strip_suffix(['-', '\u{2010}', '\u{AD}'])?;
    if !word.ends_with(char::is_alphanumeric) {
        return None;
    }
    let token = word.rsplit(char::is_whitespace).next().unwrap_or_default();
    let word = token.trim_start_matches(|letter: char| !letter.is_alphanumeric());
    let is_name = word.contains(['-', '/', '_', '.', '@']) || word.chars().count() < 2;
    let is_whole = is_name || HYPHENATED.contains(&word.to_lowercase().as_str());
    let is_broken = next.is_lowercase() && word.ends_with(char::is_alphabetic) && !is_whole;
    let hyphen = text.chars().next_back().map_or(0, char::len_utf8);
    Some(if is_broken || text.ends_with('\u{AD}') { text.len() - hyphen } else { text.len() })
}

fn needs_space(text: &str, last: char, first: char, has_gaps: bool, has_whole_words: bool) -> bool {
    let is_punctuation = |letter: char| letters::is_opening(letter) || letters::is_closing(letter);
    match (letters::is_unspaced(last), letters::is_unspaced(first)) {
        (true, true) => false,
        (false, false) if letters::is_hangul(last) && letters::is_hangul(first) => has_whole_words,
        (false, false) => !letters::is_opening(last) && !is_unfinished(text),
        _ if is_punctuation(last) || is_punctuation(first) => false,
        _ => has_gaps,
    }
}

/// Whether a text ends in the middle of an address, or with a dash or a slash that has no space before it either.
fn is_unfinished(text: &str) -> bool {
    let word = text.rsplit(char::is_whitespace).next().unwrap_or_default();
    if word.contains("://") && word.ends_with(['.', '_', '=', '&', '?', '%', '#']) {
        return true;
    }
    word.chars().count() > 1 && word.ends_with(['/', '—'])
}

/// Puts separate lines below each other. Those of a program keep their indentation.
pub(super) fn listing(strips: &[Strip]) -> String {
    let left = strips.iter().map(|strip| strip.start).fold(f64::INFINITY, f64::min);
    let width = letter_width(strips);
    let indented = strips.iter().map(|strip| {
        let letters = width.map_or(0.0, |width| (strip.start - left) / width);
        let indentation = if letters < EDGE { 0.0 } else { letters.round().min(DEEPEST) };
        " ".repeat(indentation as usize) + &strip.text
    });
    indented.collect::<Vec<String>>().join("\n")
}

/// The width of a letter, if the lines are those of a program and all letters have the same.
fn letter_width(strips: &[Strip]) -> Option<f64> {
    let code = strips.iter().filter(|strip| letters::is_code(&strip.text)).count();
    let mut widths: Vec<f64> = Vec::new();
    for strip in strips {
        let count: usize = strip.text.chars().map(|letter| if letters::is_ideographic(letter) { 2 } else { 1 }).sum();
        if count >= 10 {
            widths.push(strip.length() / count as f64);
        }
    }
    widths.sort_by(f64::total_cmp);
    let middle = *widths.get(widths.len() / 2)?;
    let is_even = widths.iter().all(|width| (width - middle).abs() <= 0.06 * middle);
    (2 * code >= strips.len() && widths.len() > 1 && is_even).then_some(middle)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn joined(lines: &[&str]) -> String {
        let mut text = String::new();
        for line in lines {
            append(&mut text, line, true, false);
        }
        text
    }

    #[test]
    fn puts_spaces_only_where_words_need_them() {
        assert_eq!(joined(&["one", "two"]), "one two");
        assert_eq!(joined(&["把圖片", "貼上"]), "把圖片貼上");
        assert_eq!(joined(&["テキスト", "を読む"]), "テキストを読む");
        assert_eq!(joined(&["按下 Return，", "or Escape"]), "按下 Return，or Escape");
        assert_eq!(joined(&["開啟", "Finder"]), "開啟 Finder");
        assert_eq!(joined(&["一張（例如", "PNG）圖片"]), "一張（例如 PNG）圖片");
        assert_eq!(joined(&["一張「", "PNG」圖片"]), "一張「PNG」圖片");
        assert_eq!(joined(&["and/", "or"]), "and/or");
        assert_eq!(joined(&["see https://example.com/?", "page=2"]), "see https://example.com/?page=2");
    }

    #[test]
    fn mends_broken_words() {
        assert_eq!(joined(&["an exam-", "ple"]), "an example");
        assert_eq!(joined(&["exam\u{AD}", "Ple"]), "examPle");
        for (line, next) in [("a well-", "known"), ("state-of-", "the-art"), ("e-", "mail"), ("Anglo-", "Saxon")] {
            assert_eq!(joined(&[line, next]), format!("{line}{next}"));
        }
        assert_eq!(joined(&["2026-", "12-29"]), "2026-12-29");
        assert_eq!(joined(&["one -", "two"]), "one - two");
    }
}
