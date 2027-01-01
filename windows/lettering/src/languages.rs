//! What is different from one language to the next.

use std::ops::Range;

use screenshot_reading::{Area, is_dense};
use screenshot_translation::PageBlock;

/// Where the lines of these begin on the right.
const LEFTWARD: [&str; 11] = ["ar", "ckb", "dv", "fa", "he", "iw", "ps", "sd", "ug", "ur", "yi"];

/// What a text ends a line with.
const LINE_ENDS: [char; 7] = ['\n', '\r', '\u{B}', '\u{C}', '\u{85}', '\u{2028}', '\u{2029}'];

/// Whether the first part of a BCP 47 tag is one of these.
fn is_one_of(language: &str, families: &[&str]) -> bool {
    let family = language.split(['-', '_']).next().unwrap_or_default();
    families.iter().any(|known| known.eq_ignore_ascii_case(family))
}

/// Chinese, Japanese and Korean.
pub(crate) fn is_dense_language(language: &str) -> bool {
    is_one_of(language, &["zh", "ja", "ko", "yue"])
}

pub(crate) fn is_leftward(language: &str) -> bool {
    is_one_of(language, &LEFTWARD)
}

/// Whether there is a little air between its characters and Latin letters. Korean has spaces of its own there.
pub(crate) fn wants_air(language: &str) -> bool {
    is_dense_language(language) && !is_one_of(language, &["ko"])
}

fn is_traditional(language: &str) -> bool {
    let tag = language.to_ascii_lowercase();
    ["hant", "-tw", "-hk", "-mo"].iter().any(|part| tag.contains(part))
}

/// A character that is about as high as they get, to know where the middle of a line is.
pub(crate) fn character(language: &str) -> &'static str {
    if is_one_of(language, &["ko"]) {
        "한"
    } else if is_traditional(language) {
        "國"
    } else {
        "国"
    }
}

/// A few characters of a language that is written with them.
pub(crate) fn characters(language: &str) -> &'static str {
    if is_one_of(language, &["ja"]) {
        "国際設定ファイルを表示"
    } else if is_one_of(language, &["ko"]) {
        "한국어 설정 파일 표시"
    } else if is_traditional(language) {
        "國際設定檔案顯示語言"
    } else {
        "国际设置文件显示语言"
    }
}

/// Most of the text is Chinese, Japanese or Korean. The core measures these in another way, and a few of their
/// characters decide how high a line is.
pub(crate) fn is_dense_block(block: &PageBlock) -> bool {
    let dense = block.text.chars().filter(|letter| is_dense(*letter)).count();
    dense > 0 && 4 * dense >= block.text.chars().filter(|letter| letter.is_alphabetic()).count()
}

/// The lines run down.
pub(crate) fn is_vertical_block(block: &PageBlock) -> bool {
    let is_high = |line: &&Area| line.height > 1.5 * line.width;
    block.text.chars().count() > 2
        && is_dense_block(block)
        && 2 * block.lines.iter().filter(is_high).count() > block.lines.len()
}

/// Whether some of the letters are as high as capitals. Without them the core cannot tell how large the others are.
pub(crate) fn shows_height(text: &str) -> bool {
    text.chars().any(|letter| letter.is_uppercase() || letter.is_numeric() || "bdfhijklt".contains(letter))
}

/// The same text without an end of a line in it.
pub(crate) fn in_one_line(text: &str) -> String {
    text.replace(LINE_ENDS, " ")
}

/// What can be written of a text: lines and letters. Anything else would be seen as an empty box.
pub(crate) fn cleaned(text: &str) -> String {
    let text = text.replace("\r\n", "\n");
    let letters = text.chars().filter_map(|letter| match letter {
        '\t' => Some(' '),
        _ if LINE_ENDS.contains(&letter) => Some('\n'),
        // Words may be parted there, which nobody does here.
        '\u{AD}' => None,
        _ => (!letter.is_control()).then_some(letter),
    });
    letters.collect()
}

/// What a letter is, seen from its neighbor.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Dense,
    Latin,
    Other,
}

impl Kind {
    fn of(letter: char) -> Self {
        match letter {
            '\u{3040}'..='\u{30FF}'
            | '\u{3400}'..='\u{4DBF}'
            | '\u{4E00}'..='\u{9FFF}'
            | '\u{AC00}'..='\u{D7AF}'
            | '\u{F900}'..='\u{FAFF}'
            | '\u{20000}'..='\u{3FFFF}' => Self::Dense,
            // The signs of keys, such as ⌘ and ⇧, stand among the letters.
            '\u{21E7}' | '\u{2300}'..='\u{23FF}' => Self::Latin,
            _ if letter.is_alphanumeric() => Self::Latin,
            _ => Self::Other,
        }
    }
}

/// Something above, below or around the letter before it.
fn is_mark(letter: char) -> bool {
    matches!(letter, '\u{300}'..='\u{36F}' | '\u{3099}' | '\u{309A}' | '\u{FE00}'..='\u{FE0F}')
}

/// The characters after which the script changes between Chinese, Japanese or Korean and Latin letters or digits, with
/// nothing in between. Places are in bytes.
pub(crate) fn seams(text: &str) -> Vec<Range<usize>> {
    let mut seams = Vec::new();
    let mut before: Option<(Kind, Range<usize>)> = None;
    for (start, letter) in text.char_indices() {
        let end = start + letter.len_utf8();
        if is_mark(letter)
            && let Some((_, place)) = &mut before
        {
            place.end = end;
            continue;
        }
        let kind = Kind::of(letter);
        if let Some((other, place)) = before.take()
            && other != kind
            && other != Kind::Other
            && kind != Kind::Other
        {
            seams.push(place);
        }
        before = Some((kind, start..end));
    }
    seams
}

#[cfg(test)]
mod tests {
    use screenshot_reading::BlockKind;

    use super::*;

    /// The characters before the air.
    fn letters(text: &str) -> Vec<(usize, &str)> {
        seams(text).into_iter().map(|place| (text[..place.start].chars().count(), &text[place])).collect()
    }

    #[test]
    fn there_is_air_between_the_scripts() {
        assert_eq!(letters("把Aurora指向 folder，3個"), [(0, "把"), (6, "a"), (17, "3")]);
        assert!(letters("Hello, world 1").is_empty() && letters("").is_empty());
        assert_eq!(letters("按⌘C拷貝"), [(0, "按"), (2, "C")]);
        // The mark goes with its letter.
        assert_eq!(letters("cafe\u{301}很好"), [(3, "e\u{301}")]);
        assert!(wants_air("zh-Hant") && wants_air("ja") && !wants_air("ko") && !wants_air("en"));
    }

    #[test]
    fn languages_are_known_by_their_first_part() {
        assert!(is_dense_language("zh-Hant-TW") && is_dense_language("JA") && !is_dense_language("en-US"));
        assert!(is_leftward("ar") && is_leftward("he-IL") && is_leftward("fa") && !is_leftward("ja"));
        assert_eq!(["zh-Hant", "zh-TW", "zh-Hans", "ja", "ko"].map(character), ["國", "國", "国", "国", "한"]);
        assert!(characters("ja").contains('を') && characters("en").chars().all(is_dense));
    }

    fn block(text: &str, lines: &[(f32, f32)]) -> PageBlock {
        let lines: Vec<Area> = lines.iter().map(|&(width, height)| Area { x: 0.0, y: 0.0, width, height }).collect();
        PageBlock {
            id: 1,
            kind: BlockKind::Paragraph,
            text: text.into(),
            area: lines[0],
            lines,
            language: None,
            is_kept: false,
            mark: None,
        }
    }

    #[test]
    fn a_few_characters_decide_about_a_block() {
        assert!(is_dense_block(&block("開啟 Finder", &[(90.0, 20.0)])));
        assert!(!is_dense_block(&block("Open the folder 圖", &[(90.0, 20.0)])));
        assert!(is_vertical_block(&block("縦書き", &[(20.0, 60.0)])));
        assert!(!is_vertical_block(&block("縦書き", &[(60.0, 20.0)])));
        assert!(!is_vertical_block(&block("一一", &[(20.0, 60.0)])), "two are hardly a column");
        assert!(!is_vertical_block(&block("Exit", &[(20.0, 60.0)])));
    }

    #[test]
    fn some_letters_show_how_large_all_of_them_are() {
        assert!(shows_height("Zoom") && shows_height("halo") && shows_height("zoom 2"));
        assert!(!shows_height("zoom") && !shows_height("save us"));
    }

    #[test]
    fn nothing_but_letters_is_written() {
        assert_eq!(cleaned("one\r\ntwo\tthree\u{7}\u{2028}four"), "one\ntwo three\nfour");
        assert_eq!(in_one_line("one\ntwo\u{2029}three"), "one two three");
    }
}
