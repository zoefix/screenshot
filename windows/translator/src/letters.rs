//! What kinds of letters there are, and how much room they take.

use screenshot_reading::is_dense;

/// Of the alphabet that most languages of Europe share.
pub fn is_latin(letter: char) -> bool {
    letter.is_alphabetic() && (letter < '\u{250}' || ('\u{1E00}'..'\u{1F00}').contains(&letter))
}

pub fn count(text: &str, is_meant: impl Fn(char) -> bool) -> usize {
    text.chars().filter(|&letter| is_meant(letter)).count()
}

/// Whether there is only one letter in a text.
pub fn is_single(text: &str) -> bool {
    text.chars().count() == 1
}

/// Whether most of a text is written from right to left.
pub fn is_leftward(text: &str) -> bool {
    let is_turned =
        |letter| matches!(letter, '\u{590}'..='\u{8FF}' | '\u{FB1D}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFC}');
    2 * count(text, |letter| letter.is_alphabetic() && is_turned(letter)) > count(text, char::is_alphabetic)
}

/// Compared with the size of the font, as in the fonts of interfaces and web pages. A single letter may be a good deal
/// off, a whole word only by a few percent.
pub fn width(letter: char) -> f32 {
    match letter {
        'i' | 'j' | 'l' | 'I' | ' ' | '.' | ',' | ':' | ';' | '!' | '|' | '\'' | '‘' | '’' | '·' => 0.27,
        'f' | 'r' | 't' | '(' | ')' | '[' | ']' | '{' | '}' | '/' | '\\' | '"' | '“' | '”' | '*' | '-' => 0.36,
        'm' | 'w' | 'M' | 'W' | '@' | '%' | '—' | '…' => 0.86,
        'A'..='Z' | '&' | '#' | '+' | '=' | '<' | '>' | '~' => 0.67,
        _ if is_dense(letter) => 1.0,
        _ => 0.55,
    }
}

/// The same for a whole text.
pub fn length(text: &str) -> f32 {
    text.chars().map(width).sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_alphabets_apart() {
        assert!("aÉßảz".chars().all(is_latin) && !"жあ漢한1. ".chars().any(is_latin));
        assert!(is_leftward("שלום עולם 42") && is_leftward("سلام ok"));
        assert!(!is_leftward("Hello שלום") && !is_leftward("42") && !is_leftward(""));
    }

    #[test]
    fn a_word_is_about_as_long_as_its_letters() {
        assert_eq!(length("設定"), 2.0);
        assert!((length("Search") - 3.2).abs() < 0.1);
        assert_eq!(length(""), 0.0);
    }
}
