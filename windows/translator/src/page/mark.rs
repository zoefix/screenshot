//! What stands in front of a text without being a part of it: the bullet or the number of an item, or the sign of a
//! comment in a program. It is the same in every language, so it stays on the screen as it is.

use screenshot_reading::is_dense;

const BULLETS: &str = "•‣◦▪▫·∙⁃・･√①②③④⑤⑥⑦⑧⑨⑩⑪⑫⑬⑭⑮⑯⑰⑱⑲⑳";
/// These mark something only when there is a space behind them.
const DASHES: &str = "-–—*+";
/// The longer ones come first.
const COMMENTS: [&str; 6] = ["<!--", "///", "/**", "//", "/*", "--"];

/// How many bytes it takes together with the space behind it. 0 when there is none, or nothing else.
pub fn length(text: &str) -> usize {
    let Some((mark, needs_space)) = mark(text) else { return 0 };
    let rest = &text[mark..];
    let item = rest.trim_start();
    let is_apart = item.len() < rest.len();
    // Chinese and Japanese go on right behind it.
    let is_item = item.chars().next().is_some_and(|first| !needs_space || is_apart || is_dense(first));
    if is_item { text.len() - item.len() } else { 0 }
}

/// Whether a text behind some code is a comment on it.
pub fn is_comment(text: &str) -> bool {
    COMMENTS.iter().any(|comment| text.starts_with(comment)) || text.starts_with("# ")
}

/// How long it is without the space, and whether there has to be one.
fn mark(text: &str) -> Option<(usize, bool)> {
    let first = text.chars().next()?;
    if let Some(comment) = COMMENTS.iter().find(|comment| text.starts_with(**comment)) {
        return Some((comment.len(), *comment == "--"));
    }
    if first == '#' {
        return Some((text.len() - text.trim_start_matches('#').len(), true));
    }
    if BULLETS.contains(first) {
        return Some((first.len_utf8(), false));
    }
    let pictures = text.len() - text.trim_start_matches(is_picture).len();
    if pictures > 0 {
        return Some((pictures, false));
    }
    if DASHES.contains(first) {
        return Some((first.len_utf8(), true));
    }
    numbered_comment(text).or_else(|| number(text))
}

/// Arrows, ticks, stars, hearts and emoji, for which reading takes some icons as well. Not those that belong to the
/// word behind them, such as ©, and not words in a circle or a box, such as ㈱.
fn is_picture(letter: char) -> bool {
    matches!(letter,
        '\u{2195}'..='\u{21FF}'
        | '\u{2300}'..='\u{2307}'
        | '\u{230C}'..='\u{2328}'
        | '\u{232B}'..='\u{2426}'
        | '\u{249C}'..='\u{24E9}'
        | '\u{2500}'..='\u{2767}'
        | '\u{2794}'..='\u{27BF}'
        | '\u{2800}'..='\u{28FF}'
        | '\u{2B00}'..='\u{2BFF}'
        | '\u{3012}'
        | '\u{3013}'
        | '\u{1F000}'..='\u{1F0FF}'
        | '\u{1F300}'..='\u{1FAFF}'
        // What changes the look of the one in front, and what joins two of them.
        | '\u{FE0E}'
        | '\u{FE0F}'
        | '\u{200D}'
    )
}

/// "12 // ", where a program is shown with the numbers of its lines.
fn numbered_comment(text: &str) -> Option<(usize, bool)> {
    let rest = text.trim_start_matches(|letter: char| letter.is_ascii_digit());
    let sign = rest.trim_start();
    if rest.len() == text.len() || sign.len() == rest.len() {
        return None;
    }
    let comment = COMMENTS.iter().find(|comment| **comment != "--" && sign.starts_with(**comment))?;
    Some((text.len() - sign.len() + comment.len(), false))
}

/// "1.", "12)", "(3)" or "a)".
fn number(text: &str) -> Option<(usize, bool)> {
    let enclosed = text.strip_prefix(['(', '（']);
    let inside = enclosed.unwrap_or(text);
    let (name, rest) = inside.split_at(inside.bytes().take_while(u8::is_ascii_alphanumeric).count());
    let is_letter = name.len() == 1 && name.bytes().all(|byte| byte.is_ascii_alphabetic());
    let is_number = (1..=3).contains(&name.len()) && name.bytes().all(|byte| byte.is_ascii_digit());
    let close = rest.chars().next()?;
    let closes = if enclosed.is_some() { ")）".contains(close) } else { ".)）、．".contains(close) };
    let length = text.len() - rest.len() + close.len_utf8();
    ((is_letter || is_number) && closes).then_some((length, close.is_ascii()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_what_stands_in_front_of_a_text() {
        for (text, expected) in [
            ("• First item", 2),
            ("•First", 1),
            ("- First", 2),
            ("1. First", 3),
            ("12) First", 4),
            ("(3) First", 4),
            ("a) First", 3),
            ("1.安裝", 2),
            ("// Say hello", 3),
            ("/// Says hello", 4),
            ("/* Hello */", 3),
            ("# Heading", 2),
            ("## Heading", 3),
            ("-- Comment", 3),
            ("<!-- Note", 5),
            ("✓ Toolbar", 2),
            ("♥顯示工具列", 1),
            ("❤\u{FE0F} Liked", 3),
            ("🎉🎉 Party", 3),
            ("・上着", 1),
            ("√ Done", 2),
            ("12 // Say hello", 6),
        ] {
            assert_eq!(text[..length(text)].chars().count(), expected, "{text}");
        }
    }

    #[test]
    fn a_sentence_has_none() {
        for text in [
            "© 2026 Aurora",
            "㈱山田",
            "℃",
            "12 files // folders",
            "5 -- 3",
            "First",
            "-5 degrees",
            "1.5 GB",
            "2026. The end",
            "e.g. this",
            "#topic",
            "•",
            "1. ",
            "",
            "(and) so",
            "→ Next",
            "≤ 5 files",
        ] {
            assert_eq!(length(text), 0, "{text}");
        }
    }

    #[test]
    fn a_comment_follows_the_code() {
        assert!(is_comment("// now") && is_comment("# now") && is_comment("/* now */"));
        assert!(!is_comment("#now") && !is_comment("now //") && !is_comment(""));
    }
}
