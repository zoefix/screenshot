//! What kinds of letters there are.

/// Chinese characters, kana, hangul and the punctuation that goes with them. They are twice as wide as Latin letters.
pub(crate) fn is_wide(letter: char) -> bool {
    matches!(letter,
        '\u{1100}'..='\u{11FF}'
        | '\u{2E80}'..='\u{A4CF}'
        | '\u{A960}'..='\u{A97F}'
        | '\u{AC00}'..='\u{D7FF}'
        | '\u{F900}'..='\u{FAFF}'
        | '\u{FE30}'..='\u{FE4F}'
        | '\u{FF01}'..='\u{FF60}'
        | '\u{FFE0}'..='\u{FFE6}'
        | '\u{20000}'..='\u{3FFFF}'
    )
}

/// Whether words of its script follow each other without a space, or, as in Korean, have endings that belong to the
/// sentence.
pub(crate) fn is_unspaced(letter: char) -> bool {
    is_wide(letter)
        || matches!(letter,
            '\u{E00}'..='\u{EFF}' | '\u{1000}'..='\u{109F}' | '\u{1780}'..='\u{17FF}' | '\u{FF61}'..='\u{FF9F}'
        )
}

/// Whether a letter or a digit is a part of the word next to it.
pub(crate) fn is_word(letter: char) -> bool {
    letter == '_' || (letter.is_alphanumeric() && !is_unspaced(letter))
}

/// The room that a text takes, in Latin letters.
pub(crate) fn width(text: &str) -> usize {
    text.chars().map(|letter| if is_wide(letter) { 2 } else { 1 }).sum()
}

/// The value of a digit, also of an Arabic, Persian, Indian, Bengali, Thai or wide one.
pub(crate) fn digit(letter: char) -> Option<u32> {
    let zeros = ['0', '\u{660}', '\u{6F0}', '\u{966}', '\u{9E6}', '\u{E50}', '\u{FF10}'];
    zeros.into_iter().find_map(|zero| u32::from(letter).checked_sub(zero.into()).filter(|&value| value < 10))
}

/// Whether a character cannot be seen, but turns the text around it, joins it or hides something in it.
pub(crate) fn is_invisible(letter: char) -> bool {
    matches!(letter,
        '\u{AD}'
        | '\u{61C}'
        | '\u{180E}'
        | '\u{200B}'
        | '\u{200E}'
        | '\u{200F}'
        | '\u{202A}'..='\u{202E}'
        | '\u{2060}'..='\u{206F}'
        | '\u{FEFF}'
        | '\u{FFF9}'..='\u{FFFB}'
        | '\u{E0000}'..='\u{E007F}'
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn measures_in_latin_letters() {
        assert_eq!(width("Settings"), 8);
        assert_eq!(width("通知"), 4);
        assert_eq!(width("설정。"), 6);
        assert_eq!(width(""), 0);
    }

    #[test]
    fn reads_the_digits_of_every_script() {
        for text in
            ["0123456789", "٠١٢٣٤٥٦٧٨٩", "۰۱۲۳۴۵۶۷۸۹", "०१२३४५६७८९", "০১২৩৪৫৬৭৮৯", "๐๑๒๓๔๕๖๗๘๙", "０１２３４５６７８９"]
        {
            assert!(text.chars().map(digit).eq((0..10_u32).map(Some)), "{text}");
        }
        assert!("aé三½².".chars().all(|letter| digit(letter).is_none()));
    }

    #[test]
    fn tells_words_from_scripts_without_spaces() {
        assert!("aÉжאب5_".chars().all(is_word));
        assert!("漢かカ한ไ -.".chars().all(|letter| !is_word(letter)));
        assert!("漢かカｶ한ไ".chars().all(is_unspaced));
    }
}
