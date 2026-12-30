//! What a translation has to be like. Neither the screen nor a model can be trusted.

use crate::letters::{digit, is_invisible, width};
use crate::markers::{Piece, pieces};
use crate::numbers;

/// The longest translation, in characters.
const MAX_LENGTH: usize = 2_000;
/// How many times wider than its source a translation may be. A few characters may always become a whole word.
const MAX_GROWTH: usize = 4;
const MIN_WIDTH: usize = 8;

/// The translation without anything that nobody can see, or none if it does not match its source.
pub(super) fn checked(source: &str, translation: &str) -> Option<String> {
    let text = clean(translation, source.contains('\n'))?;
    let is_short = text.chars().count() <= MAX_LENGTH && width(&text) <= MAX_GROWTH * width(source).max(MIN_WIDTH);
    let has_markers = markers(&text) == markers(source) && (!touches_digit(&text) || touches_digit(source));
    (!text.is_empty() && is_short && has_markers && numbers::agree(source, &text)).then_some(text)
}

/// Removes invisible characters and needless spaces. Lines only stay if the source has some as well.
fn clean(text: &str, has_lines: bool) -> Option<String> {
    let mut cleaned = String::with_capacity(text.len());
    for letter in text.chars() {
        let letter = match letter {
            '\r' => continue,
            '\n' | '\u{2028}' | '\u{2029}' if has_lines => '\n',
            '\n' | '\u{2028}' | '\u{2029}' | '\t' => ' ',
            _ if letter.is_control() => return None,
            _ if is_invisible(letter) => continue,
            _ => letter,
        };
        if letter != ' ' || !cleaned.ends_with(' ') {
            cleaned.push(letter);
        }
    }
    Some(cleaned.trim().to_owned())
}

/// The numbers of all markers in order, or none if there is a bracket that belongs to no marker.
fn markers(text: &str) -> Option<Vec<usize>> {
    let mut markers = Vec::new();
    for piece in pieces(text) {
        match piece {
            Piece::Text(_) => {}
            Piece::Marker(number) => markers.push(number),
            Piece::Stray => return None,
        }
    }
    markers.sort_unstable();
    Some(markers)
}

/// Whether a digit stands right beside a marker, where it would become a part of the number that comes back there.
fn touches_digit(text: &str) -> bool {
    let is_digit = |letter: char| digit(letter).is_some();
    let pieces: Vec<Piece> = pieces(text).collect();
    pieces.windows(2).any(|pair| match pair {
        [Piece::Marker(_), Piece::Text(text)] => text.trim_start_matches(['.', ',']).starts_with(is_digit),
        [Piece::Text(text), Piece::Marker(_)] => text.trim_end_matches(['.', ',']).ends_with(is_digit),
        _ => false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn passes(source: &str, translation: &str) {
        assert_eq!(checked(source, translation).as_deref(), Some(translation), "{source} | {translation}");
    }

    fn fails(source: &str, translation: &str) {
        assert_eq!(checked(source, translation), None, "{source} | {translation}");
    }

    #[test]
    fn a_translation_may_be_longer_but_not_by_much() {
        passes("Hi", "Selamat datang di aplikasi kami");
        passes("通知", "Notifications");
        passes("OK", "確定");
        fails("OK", "這不是翻譯，而是模型自己寫的一長串說明文字");
        fails("Save", &"存".repeat(17));
        passes("Save", &"存".repeat(16));
        let (source, long) = ("a".repeat(1_000), "b".repeat(2_000));
        passes(&source, &long);
        fails(&source, &format!("{long}b"));
        fails("Save", "");
        fails("Save", " \u{200B}\n");
    }

    #[test]
    fn markers_have_to_match() {
        passes("Press ⟦1⟧ or ⟦2⟧", "按 ⟦2⟧ 或 ⟦1⟧");
        fails("Press ⟦1⟧ or ⟦2⟧", "按 ⟦1⟧");
        fails("Press ⟦1⟧ or ⟦2⟧", "按 ⟦1⟧ 或 ⟦1⟧ 或 ⟦2⟧");
        fails("Press ⟦1⟧", "按 ⟦2⟧");
        fails("Press ⟦1⟧", "按 ⟦1⟧ ⟦");
        fails("Press it", "按 ⟦1⟧");
        fails("Costs ⟦1⟧", "價格 ⟦1⟧0");
        fails("Costs ⟦1⟧", "價格 ⟦1⟧,000");
        fails("Costs ⟦1⟧", "價格 1⟦1⟧");
        passes("Costs ⟦1⟧, 5 left", "價格 ⟦1⟧, 剩 5 個");
    }

    #[test]
    fn numbers_have_to_match() {
        passes("3 of 47 files", "47 個檔案中的 3 個");
        passes("Three files", "3 個檔案");
        passes("March 5", "3 月 5 日");
        fails("47 files", "74 個檔案");
        fails("Delete files", "刪除 47 個檔案");
    }

    #[test]
    fn control_characters_are_no_text() {
        for letter in ['\0', '\u{7}', '\u{8}', '\u{1B}', '\u{7F}', '\u{85}', '\u{9B}'] {
            fails("Save", &format!("儲{letter}存"));
        }
    }

    #[test]
    fn invisible_characters_are_left_out() {
        for letter in [
            '\u{202E}',
            '\u{202A}',
            '\u{2066}',
            '\u{2069}',
            '\u{200E}',
            '\u{200F}',
            '\u{61C}',
            '\u{200B}',
            '\u{FEFF}',
            '\u{E0041}',
        ] {
            assert_eq!(checked("Save", &format!("儲{letter}存")).as_deref(), Some("儲存"), "{letter:?}");
        }
        // Persian and some emoji need this one.
        passes("I want", "می\u{200C}خواهم");
        passes("Family 👨\u{200D}👩\u{200D}👧", "家庭 👨\u{200D}👩\u{200D}👧");
    }

    #[test]
    fn lines_stay_only_where_there_were_some() {
        assert_eq!(checked("One line", "一\n行").as_deref(), Some("一 行"));
        assert_eq!(checked("One line", "一 \r\n\t 行\n").as_deref(), Some("一 行"));
        assert_eq!(checked("Two\nlines", "兩\r\n行\n").as_deref(), Some("兩\n行"));
        assert_eq!(checked("Two\nlines", "兩\u{2028}行").as_deref(), Some("兩\n行"));
    }
}
