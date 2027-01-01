//! What somebody has typed, compared with what was there.

/// The glossary takes no more than this, in characters.
const LONGEST_WORD: usize = 80;

/// The same text with plain line breaks. Controls have several kinds of them.
fn plain(text: &str) -> String {
    text.replace("\r\n", "\n").replace(['\r', '\u{B}', '\u{2028}', '\u{2029}'], "\n")
}

/// The new text, if it is one.
pub fn changed(typed: &str, before: &str) -> Option<String> {
    let typed = plain(typed);
    (typed.trim() != plain(before).trim()).then_some(typed)
}

/// What to offer for the glossary: what is selected, or all of the text if that could be a word.
pub fn offered(selected: Option<String>, text: &str) -> String {
    let word = selected.filter(|selected| !selected.trim().is_empty());
    let word = word.or_else(|| (text.chars().count() <= LONGEST_WORD).then(|| text.to_owned())).unwrap_or_default();
    word.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_break_is_no_change() {
        assert_eq!(changed("一\r\n二", "一\n二"), None);
        assert_eq!(changed("一\u{B}二\r", "一\n二"), None);
        assert_eq!(changed("一\r二三", "一\n二").as_deref(), Some("一\n二三"));
        assert_eq!(changed("", "一").as_deref(), Some(""), "the original comes back");
    }

    #[test]
    fn offers_what_could_be_a_word() {
        assert_eq!(offered(Some(" Aurora ".into()), "Aurora builds"), "Aurora");
        assert_eq!(offered(Some("\n".into()), "Aurora\r\nbuilds"), "Aurora builds");
        assert_eq!(offered(None, &"long ".repeat(30)), "");
    }
}
