//! What kinds of letters there are, and how much room they take.

/// Chinese characters, kana, and the punctuation that goes with them.
pub(crate) fn is_ideographic(letter: char) -> bool {
    matches!(letter,
        '\u{2E80}'..='\u{312F}'
        | '\u{3190}'..='\u{4DBF}'
        | '\u{4E00}'..='\u{A4CF}'
        | '\u{F900}'..='\u{FAFF}'
        | '\u{FE30}'..='\u{FE4F}'
        | '\u{FF01}'..='\u{FF9F}'
        | '\u{FFE0}'..='\u{FFE6}'
        | '\u{20000}'..='\u{3FFFF}'
    )
}

pub(crate) fn is_hangul(letter: char) -> bool {
    matches!(letter,
        '\u{1100}'..='\u{11FF}' | '\u{3130}'..='\u{318F}' | '\u{A960}'..='\u{A97F}' | '\u{AC00}'..='\u{D7FF}'
    )
}

/// Whether the words of its script follow each other without a space: Chinese and Japanese, but also Thai, Lao, Burmese
/// and Khmer.
pub(crate) fn is_unspaced(letter: char) -> bool {
    is_ideographic(letter)
        || matches!(letter, '\u{E00}'..='\u{EFF}' | '\u{1000}'..='\u{109F}' | '\u{1780}'..='\u{17FF}')
}

/// Hebrew, Arabic and the scripts related to them.
pub(crate) fn is_right_to_left(letter: char) -> bool {
    matches!(letter, '\u{590}'..='\u{8FF}' | '\u{FB1D}'..='\u{FDFF}' | '\u{FE70}'..='\u{FEFC}')
}

/// Punctuation that stays with what follows it.
pub(crate) fn is_opening(letter: char) -> bool {
    "([{“‘「『（［｛〈《【〔".contains(letter)
}

/// Punctuation that stays with what comes before it.
pub(crate) fn is_closing(letter: char) -> bool {
    ",.;:!?)]}”’%…、。，．；：！？）］｝〉》】〕」』％".contains(letter)
}

/// How wide a letter is in the fonts of interfaces and web pages, as a multiple of the font size. A single one may be a
/// good deal off, a whole line only by a few percent.
pub(crate) fn width(letter: char) -> f64 {
    match letter {
        '\u{300}'..='\u{36F}' | '\u{200B}'..='\u{200F}' | '\u{FE00}'..='\u{FE0F}' => 0.0,
        'i' | 'j' | 'l' | 'I' | ' ' | '.' | ',' | ':' | ';' | '!' | '|' | '\'' | '‘' | '’' | '·' => 0.27,
        'f' | 'r' | 't' | '(' | ')' | '[' | ']' | '{' | '}' | '/' | '\\' | '"' | '“' | '”' | '*' => 0.36,
        '-' => 0.45,
        '0'..='9' => 0.62,
        'm' | 'w' | 'M' | 'W' | '@' | '%' | '—' | '…' => 0.86,
        'A'..='Z' | '&' | '#' | '+' | '=' | '<' | '>' | '~' => 0.67,
        '\u{FF61}'..='\u{FF9F}' => 0.5,
        _ if is_ideographic(letter) || is_hangul(letter) || letter >= '\u{1F000}' => 1.0,
        _ => 0.55,
    }
}

/// The width of a text in font sizes.
pub(crate) fn measure(text: &str) -> f64 {
    text.chars().map(width).sum()
}

/// Whether a text ends the way sentences do, whatever quotation marks or brackets follow.
pub(crate) fn ends_sentence(text: &str) -> bool {
    let sentence = text.trim_end_matches(['"', '\'', '”', '’', ')', '）', '」', '』']);
    sentence.ends_with(['.', '!', '?', '…', '。', '！', '？'])
}

/// Whether a line looks like code, an address or the output of a program rather than like a sentence.
pub(crate) fn is_code(text: &str) -> bool {
    let text = text.trim_end();
    let symbols = text.chars().filter(|&letter| "{}[]()<>;=|&$\\_#*+/^~`".contains(letter)).count();
    let letters = text.chars().filter(|letter| !letter.is_whitespace()).count();
    text.ends_with([';', '{', '}']) || 8 * symbols >= letters
}

/// Whether a line belongs to a program for certain. Those above and below it do not go on in it, whatever they look like.
pub(crate) fn is_program(text: &str) -> bool {
    let text = text.trim();
    let is_call = text.split_once('(').is_some_and(|(name, rest)| {
        let is_name = name.chars().all(|letter| letter.is_ascii_alphanumeric() || "_.".contains(letter));
        // But not (s) for the plural.
        !name.is_empty() && is_name && !rest.starts_with("s)")
    });
    text.ends_with(['{', '}'])
        || (text.ends_with(';') && text.contains(['=', '(']))
        || ["//", "/*"].iter().any(|comment| text.starts_with(comment))
        || is_call
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_scripts_apart() {
        assert!("漢字かなカナ。「」，（１、㐀".chars().all(is_ideographic));
        assert!("abcé1.-—“”한글ไทย".chars().all(|letter| !is_ideographic(letter)));
        assert!("한글ㄱᄀ".chars().all(is_hangul));
        assert!("字あไทย".chars().all(is_unspaced));
        assert!(!is_unspaced('한') && !is_unspaced('a'));
        assert!("שלוםسلام".chars().all(is_right_to_left));
    }

    #[test]
    fn estimates_the_width_of_a_line() {
        assert_eq!(measure("繁體中文，"), 5.0);
        assert_eq!(measure("e\u{301}"), measure("e"));
        // Latin letters are half as wide as the font is high, give or take a little.
        let text = "The quick brown fox jumps over 9 dogs";
        let average = measure(text) / text.len() as f64;
        assert!((0.45..0.55).contains(&average), "{average}");
    }

    #[test]
    fn knows_the_end_of_a_sentence() {
        for text in ["Done.", "Done!”", "真的嗎？」", "(See below.)", "Wait…", "好。"] {
            assert!(ends_sentence(text), "{text}");
        }
        for text in ["Done", "First,", "Name:", "", "你好"] {
            assert!(!ends_sentence(text), "{text}");
        }
    }

    #[test]
    fn tells_code_from_sentences() {
        for text in ["let a = b[0];", "}", "$ ls /usr/local | wc -l", "https://example.com/a/b?c=d&e=f"] {
            assert!(is_code(text), "{text}");
        }
        for text in ["return a;", "foo.bar(1)", "print() // Now", "// Says hello", "} else {", "int a = 5;"] {
            assert_eq!(is_program(text), text != "return a;", "{text}");
        }
        for text in ["Option(s) are", "Note (see below)", "https://example.com/a", "to use it; or", "f", "", "(or not)"]
        {
            assert!(!is_program(text), "{text}");
        }
        for text in ["The image (a screenshot) was saved.", "圖片已經儲存（在桌面）。", "Well-known names"]
        {
            assert!(!is_code(text), "{text}");
        }
    }
}
