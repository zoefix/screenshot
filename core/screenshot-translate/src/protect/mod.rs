//! What no translation may change: addresses, paths, code, keys, numbers, and the words that the user has fixed.

mod address;
mod code;
mod keys;
mod number;
mod path;
mod words;

use std::iter::zip;

use crate::job::{Block, Term};
use crate::letters::{digit, is_unspaced, is_word};
use crate::markers::{is_bracket, marker};
use words::Words;

pub use code::code_lengths;

/// A text that is ready to be translated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Prepared {
    /// `kept` is what the markers ⟦1⟧, ⟦2⟧ and so on stand for, in this order.
    Text { text: String, kept: Vec<String> },
    /// There is nothing to translate, only numbers, symbols, addresses, code or fixed words.
    Nothing,
}

/// Replaces everything that has to stay as it is with markers. `restore` puts it back.
pub fn prepare(blocks: &[Block], glossary: &[Term]) -> Vec<Prepared> {
    let fixed = glossary.iter().filter(|term| term.translation.is_none()).map(|term| term.word.as_str());
    let fixed = Words::new(fixed);
    blocks.iter().map(|block| protect(&block.text, &fixed)).collect()
}

fn protect(text: &str, fixed: &Words) -> Prepared {
    let mut draft = Draft::default();
    let lines: Vec<&str> = text.split('\n').collect();
    for (index, (line, code)) in zip(&lines, code::lines(&lines)).enumerate() {
        if index > 0 {
            draft.text.push('\n');
        }
        let start = if code > 0 { line.len() - line.trim_start().len() } else { 0 };
        draft.text.push_str(&line[..start]);
        if code > 0 {
            draft.keep(&line[start..code]);
        }
        scan(&line[code..], fixed, &mut draft);
    }
    if draft.has_words { Prepared::Text { text: draft.text, kept: draft.kept } } else { Prepared::Nothing }
}

/// Goes through a line from one word to the next.
fn scan(line: &str, fixed: &Words, draft: &mut Draft) {
    let mut at = 0;
    let mut before = None;
    let mut no_file_until = 0;
    while at < line.len() {
        let rest = &line[at..];
        let file = if at < no_file_until { Err(0) } else { path::file(rest, before) };
        if let Err(length) = file {
            no_file_until = no_file_until.max(at + length);
        }
        let found = [
            fixed.longest(rest),
            keys::shortcut(rest),
            address::address(rest),
            path::path(rest, before),
            file.ok(),
            code::inline(rest, before),
            number::number(rest, before),
            rest.find(|letter| !is_bracket(letter)).or(Some(rest.len())).filter(|&length| length > 0),
        ];
        at += match found.into_iter().max().flatten() {
            Some(length) => draft.keep(&rest[..length]),
            None => draft.leave(rest),
        };
        before = line[..at].chars().next_back();
    }
}

/// A text while its parts are being replaced.
#[derive(Default)]
struct Draft {
    text: String,
    kept: Vec<String>,
    /// Where the last marker ends.
    end: usize,
    has_words: bool,
}

impl Draft {
    /// Puts a marker in the place of a part, and returns how long the part is.
    fn keep(&mut self, part: &str) -> usize {
        let between = &self.text[self.end..];
        match self.kept.last_mut() {
            // Two parts with nothing but space between them share a marker. The fewer there are, the fewer get lost.
            Some(last) if between.trim().is_empty() => {
                last.push_str(between);
                last.push_str(part);
                self.text.truncate(self.end);
            }
            _ => {
                self.kept.push(part.to_owned());
                self.text.push_str(&marker(self.kept.len()));
                self.end = self.text.len();
            }
        }
        part.len()
    }

    /// Leaves the word or the character at the beginning of `rest` to the translation, and returns how long it is.
    fn leave(&mut self, rest: &str) -> usize {
        let word = rest.find(|letter| !is_word(letter)).unwrap_or(rest.len());
        let length = if word > 0 { word } else { rest.chars().next().map_or(0, char::len_utf8) };
        let part = &rest[..length];
        let is_digit = |letter: char| digit(letter).is_some();
        // The end of a number that was too long to be read at once.
        if self.text.len() == self.end
            && part.starts_with(is_digit)
            && self.kept.last().is_some_and(|last| last.ends_with(is_digit))
        {
            return self.keep(part);
        }
        let letters = part.chars().filter(|letter| letter.is_alphabetic()).count();
        // A single letter is mostly a label, unless it is a word on its own as in Chinese.
        self.has_words |= letters > 1 || (letters > 0 && part.starts_with(is_unspaced));
        self.text.push_str(part);
        length
    }
}

/// Whether something with a sign in front may start behind this letter: a negative number, an option or a path.
fn is_open(before: Option<char>) -> bool {
    before.is_none_or(|letter| letter.is_whitespace() || is_unspaced(letter) || "([{<\"'“‘„«:,=|~•→".contains(letter))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::job::Kind;
    use crate::markers::restore;

    fn prepared(text: &str, fixed: &[&str]) -> Prepared {
        let block = Block { id: 1, kind: Kind::Paragraph, text: text.to_owned(), max_chars: 0 };
        let glossary: Vec<Term> = fixed.iter().map(|&word| Term { word: word.to_owned(), translation: None }).collect();
        prepare(&[block], &glossary).remove(0)
    }

    /// Checks what is replaced, and that putting it back leads to the same text again.
    fn keeps(source: &str, expected: &str, parts: &[&str]) {
        let Prepared::Text { text, kept } = prepared(source, &["Aurora", "極光"]) else { panic!("{source}") };
        assert_eq!(text, expected);
        assert_eq!(kept, parts, "{source}");
        assert_eq!(restore(&text, &kept).as_deref(), Some(source));
    }

    #[test]
    fn protects_what_is_the_same_in_every_language() {
        keeps(
            "Open README.md in ~/Documents, or visit https://example.com/a?b=c.",
            "Open ⟦1⟧ in ⟦2⟧, or visit ⟦3⟧.",
            &["README.md", "~/Documents", "https://example.com/a?b=c"],
        );
        keeps("Write to anna@example.com or @annafix", "Write to ⟦1⟧ or ⟦2⟧", &["anna@example.com", "@annafix"]);
        keeps("Use `npm run build` or getName()", "Use ⟦1⟧ or ⟦2⟧", &["`npm run build`", "getName()"]);
        keeps("Version 26.4 needs 1.2.3-beta.1", "Version ⟦1⟧ needs ⟦2⟧", &["26.4", "1.2.3-beta.1"]);
        keeps("Save 50% ($1,299.00) on 16 GB", "Save ⟦1⟧ (⟦2⟧) on ⟦3⟧", &["50%", "$1,299.00", "16 GB"]);
        keeps("Press ⌘C, then Ctrl+Shift+T", "Press ⟦1⟧, then ⟦2⟧", &["⌘C", "Ctrl+Shift+T"]);
        keeps("Aurora is not AURORA", "⟦1⟧ is not AURORA", &["Aurora"]);
    }

    #[test]
    fn finds_it_without_spaces_as_well() {
        keeps(
            "請按⌘C複製，再到https://example.com貼上。",
            "請按⟦1⟧複製，再到⟦2⟧貼上。",
            &["⌘C", "https://example.com"],
        );
        keeps("極光共 1,234 個檔案（5.6 GB）", "⟦1⟧共 ⟦2⟧ 個檔案（⟦3⟧）", &["極光", "1,234", "5.6 GB"]);
        keeps("编辑config.json文件，版本v2.0", "编辑⟦1⟧文件，版本⟦2⟧", &["config.json", "v2.0"]);
        keeps("開啟/usr/local/bin資料夾", "開啟⟦1⟧資料夾", &["/usr/local/bin"]);
        keeps("2026年12月29日に更新", "⟦1⟧年12月29日に更新", &["2026"]);
        keeps("価格は¥1,200（税込）です", "価格は⟦1⟧（税込）です", &["¥1,200"]);
        keeps("Ctrl+C를 누르면 50% 할인", "⟦1⟧를 누르면 ⟦2⟧ 할인", &["Ctrl+C", "50%"]);
    }

    #[test]
    fn small_numbers_stay_because_grammar_needs_them() {
        for text in
            ["You have 3 new messages", "第3章 開始使用", "50万人が利用", "파일 3개", "Updated 5m ago", "March 5"]
        {
            keeps(text, text, &[]);
        }
    }

    #[test]
    fn neighbors_share_a_marker() {
        keeps("Sizes: 16 GB 32 GB\n64 GB", "Sizes: ⟦1⟧", &["16 GB 32 GB\n64 GB"]);
        keeps("Do this:\n$ cd src\n$ npm test\nDone", "Do this:\n⟦1⟧\nDone", &["$ cd src\n$ npm test"]);
    }

    #[test]
    fn code_keeps_its_comments_open() {
        keeps(
            "func hi() {\n    // Say hello\n    print(\"Hi\") // now\n}",
            "⟦1⟧\n    // Say hello\n    ⟦2⟧ // now\n⟦3⟧",
            &["func hi() {", "print(\"Hi\")", "}"],
        );
    }

    #[test]
    fn brackets_in_the_text_are_no_markers() {
        keeps("⟦1⟧ is a marker ⟧", "⟦1⟧1⟦2⟧ is a marker ⟦3⟧", &["⟦", "⟧", "⟧"]);
    }

    #[test]
    fn says_when_there_is_nothing_to_translate() {
        for text in [
            "",
            " \n ",
            "42",
            "1,234\n5,678",
            "50%",
            "–",
            "😀",
            "⌘C",
            "A",
            "x = 5",
            "https://example.com",
            "anna@example.com",
            "src/main.rs",
            "報告.pdf",
            "let total = items.count;",
            "$ npm install",
            "2026-12-29 14:20",
            "Aurora",
            "極光",
            "⟦",
        ] {
            assert_eq!(prepared(text, &["Aurora", "極光"]), Prepared::Nothing, "{text}");
        }
        for text in ["OK", "開", "ไป", "Привет"] {
            keeps(text, text, &[]);
        }
    }

    #[test]
    fn strange_texts_do_no_harm() {
        for part in [
            "a.", "a/", "(", "`", "{", "<", "-", "@", "+1 ", "Ctrl+", "a@", "$", "⟦", "報", "，", "a_b.c(", "\\", "1,",
            "%", "é", "\u{301}", "٣", "\u{200F}", "\r", ":", "://",
        ] {
            let text = format!("Read {}", part.repeat(1_000));
            if let Prepared::Text { text: draft, kept } = prepared(&text, &["Aurora"]) {
                assert_eq!(restore(&draft, &kept), Some(text), "{part}");
            }
        }
        for length in [64, 65, 67, 68, 130] {
            let number = "1".repeat(length);
            keeps(&format!("Read {number} times"), "Read ⟦1⟧ times", &[&number]);
        }
    }

    #[test]
    fn every_block_has_its_own_markers() {
        let blocks = [1, 2].map(|id| Block { id, kind: Kind::Button, text: format!("Save {id}0%"), max_chars: 9 });
        let kept = |part: &str| Prepared::Text { text: "Save ⟦1⟧".to_owned(), kept: vec![part.to_owned()] };
        assert_eq!(prepare(&blocks, &[]), [kept("10%"), kept("20%")]);
        assert!(prepare(&[], &[]).is_empty());
    }
}
