//! What a translation has to be like. Neither the screen nor a model can be trusted.

use crate::letters::{digit, is_invisible, width};
use crate::markers::{OPEN, Piece, pieces};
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
    let has_markers = markers(&text) == markers(source);
    let apart = with_dates_apart(&text, source);
    let has_numbers = numbers::agree(source, &apart) && (!adds_to_kept(&apart, source) || adds_to_kept(source, source));
    (!text.is_empty() && is_short && has_markers && has_numbers).then_some(text)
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

/// The same text, but in a date like 29.12.⟦1⟧ the day and the month are numbers of their own if the source has them.
fn with_dates_apart(text: &str, source: &str) -> String {
    let mut apart = String::with_capacity(text.len());
    for part in text.split_inclusive(OPEN) {
        let front = part.strip_suffix(OPEN).unwrap_or_default();
        let date = date(front).replace('.', " ");
        if !date.is_empty() && numbers::has_all(source, &date) {
            apart.extend([&front[..front.len() - date.len()], &date]);
            apart.push(OPEN);
        } else {
            apart.push_str(part);
        }
    }
    apart
}

/// The day and the month, or only the month, if a text ends with them and a full stop.
fn date(text: &str) -> &str {
    let front = text.trim_end_matches(|letter| letter == '.' || is_digit(letter));
    let date = &text[front.len()..];
    let is_part = |part: &str| (1..=2).contains(&part.chars().count());
    let is_date = |date: &str| date.split('.').count() <= 2 && date.split('.').all(is_part);
    if date.strip_suffix('.').is_some_and(is_date) { date } else { "" }
}

/// Whether something beside a marker would become a part of the number that may come back there: a digit, a group of
/// three behind a space, or a word for a size.
fn adds_to_kept(text: &str, source: &str) -> bool {
    let all: Vec<Piece> = pieces(text).collect();
    all.windows(2).any(|pair| match pair {
        [Piece::Marker(number), Piece::Text(text)] => {
            text.trim_start_matches(['.', ',']).starts_with(is_digit)
                || thousands(text).is_some_and(|group| !numbers::has_all(source, group))
                || (numbers::size(text).is_some() && !has_word_behind(source, *number))
        }
        [Piece::Text(text), Piece::Marker(_)] => text.trim_end_matches(['.', ',']).ends_with(is_digit),
        _ => false,
    })
}

/// Three digits behind a space, as at the end of 10 000.
fn thousands(text: &str) -> Option<&str> {
    let text = text.strip_prefix([' ', '\u{A0}', '\u{2009}', '\u{202F}'])?;
    let group = &text[..text.len() - text.trim_start_matches(is_digit).len()];
    (group.chars().count() == 3).then_some(group)
}

/// Whether a word follows a marker in the source. It may be one for a size in a language that is not known here.
fn has_word_behind(source: &str, marker: usize) -> bool {
    let all: Vec<Piece> = pieces(source).collect();
    let is_word = |text: &str| text.trim_start().starts_with(char::is_alphabetic);
    all.windows(2)
        .any(|pair| matches!(pair, [Piece::Marker(number), Piece::Text(text)] if *number == marker && is_word(text)))
}

fn is_digit(letter: char) -> bool {
    digit(letter).is_some()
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
    fn nothing_beside_a_marker_makes_it_another_number() {
        for translation in
            ["價格 ⟦1⟧ 000", "價格 ⟦1⟧ 100 元", "價格 ⟦1⟧萬", "Kostet ⟦1⟧ million", "價格 1.⟦1⟧", "價格 1,⟦1⟧"]
        {
            fails("Costs ⟦1⟧", translation);
        }
        passes("⟦1⟧に200件", "In ⟦1⟧ 200 cases");
        // Nobody knows here what a word behind it means, such as that this one is a million.
        passes("⟦1⟧ Mio. Nutzer", "⟦1⟧ 百萬名使用者");
    }

    #[test]
    fn a_date_may_end_with_the_year() {
        passes("⟦1⟧年12月29日に更新", "Aktualisiert am 29.12.⟦1⟧");
        passes("⟦1⟧年3月5日", "05.03.⟦1⟧");
        passes("⟦1⟧年3月", "03.⟦1⟧");
        passes("⟦1⟧年12月29日", "29/12/⟦1⟧");
        for translation in ["28.12.⟦1⟧", "29.12⟦1⟧", "1.29.12.⟦1⟧", "2912.⟦1⟧"] {
            fails("⟦1⟧年12月29日", translation);
        }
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
