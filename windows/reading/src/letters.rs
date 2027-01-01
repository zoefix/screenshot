//! What kinds of letters there are.

/// Chinese characters, kana, hangul, and the punctuation that goes with them. All of them are about as wide as they are
/// high, and each has a place of its own.
pub fn is_dense(letter: char) -> bool {
    matches!(letter,
        '\u{2E80}'..='\u{D7FF}' | '\u{F900}'..='\u{FAFF}' | '\u{FF00}'..='\u{FFEF}' | '\u{20000}'..='\u{3FFFF}')
}

/// What belongs together when somebody clicks twice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Space,
    /// Of a script that has spaces between its words.
    Spaced,
    Ideograph,
    Hiragana,
    Katakana,
    /// Every one stands alone.
    Sign,
}

impl Kind {
    pub(crate) fn of(letter: char) -> Self {
        match letter {
            _ if letter.is_whitespace() => Self::Space,
            '\u{3041}'..='\u{309F}' => Self::Hiragana,
            '\u{30A1}'..='\u{30FA}' | '\u{30FC}'..='\u{30FF}' | '\u{31F0}'..='\u{31FF}' | '\u{FF66}'..='\u{FF9F}' => {
                Self::Katakana
            }
            '々' | '〇' | '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}' | '\u{F900}'..='\u{FAFF}' => {
                Self::Ideograph
            }
            '\u{20000}'..='\u{3FFFF}' => Self::Ideograph,
            _ if letter.is_alphanumeric() || letter == '_' => Self::Spaced,
            _ => Self::Sign,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_letters_apart() {
        assert!("漢字かなカナ한글。，１".chars().all(is_dense) && !"abcé1.-—“”".chars().any(is_dense));
        for (letters, kind) in [
            (" \t\u{3000}", Kind::Space),
            ("aé7_한", Kind::Spaced),
            ("漢々〇", Kind::Ideograph),
            ("あん", Kind::Hiragana),
            ("カー", Kind::Katakana),
            ("。・-@", Kind::Sign),
        ] {
            assert!(letters.chars().all(|letter| Kind::of(letter) == kind), "{letters:?}");
        }
    }
}
