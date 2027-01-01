//! The words that the user wants to have translated in a certain way. A model is told about them. Where nobody is
//! asked, what the user has chosen takes their place right here.

use std::cmp::Reverse;

use screenshot_reading::is_dense;
use screenshot_translate::Term;
use screenshot_translation::{Entry, Glossary};

use super::passage::open_ranges;

pub struct GlossaryWords<'a> {
    /// The longer ones first, because others may be a part of them.
    entries: Vec<&'a Entry>,
}

/// All entries, the way the core and a model get to know them.
pub fn terms(glossary: &Glossary) -> Vec<Term> {
    let term = |entry: &Entry| Term { word: entry.word.clone(), translation: entry.translation.clone() };
    glossary.entries().iter().map(term).collect()
}

impl<'a> GlossaryWords<'a> {
    pub fn new(glossary: &'a Glossary) -> Self {
        let mut entries: Vec<&Entry> = glossary.entries().iter().collect();
        entries.sort_by_key(|entry| Reverse(entry.word.chars().count()));
        Self { entries }
    }

    /// Every word, to be kept away from whoever knows nothing of the glossary.
    pub fn kept(&self) -> Vec<Term> {
        self.entries.iter().map(|entry| Term { word: entry.word.clone(), translation: None }).collect()
    }

    /// Whether these words are all there is to translate in a text. Signs, numbers and everything else that stays do
    /// not count.
    pub fn are_everything(&self, text: &str) -> bool {
        if !self.appear_in(text) || self.are_all_of(text) {
            return self.appear_in(text);
        }
        let open: Vec<&str> = open_ranges(text).into_iter().map(|range| &text[range]).collect();
        // These are signs of code and of sums, and no punctuation.
        let counts = |letter: char| letter.is_alphabetic() || "$+<=>^`|~".contains(letter);
        let has_nothing_else = |part: &&str| !self.replaced(part, |_| "").contains(counts);
        open.iter().any(|part| self.appear_in(part)) && open.iter().all(has_nothing_else)
    }

    /// With the user's words in place of the original ones in what was kept away from a model. Addresses, code and the
    /// names of files stay as they are, whatever words they have.
    pub fn translated_in_kept(&self, text: &str) -> String {
        if !self.appear_in(text) || self.are_all_of(text) {
            return self.translated(text);
        }
        let (mut result, mut end) = (String::with_capacity(text.len()), 0);
        for range in open_ranges(text) {
            result += &self.with_units_translated(&text[end..range.start]);
            end = range.end;
            result += &self.translated(&text[range]);
        }
        result + &self.with_units_translated(&text[end..])
    }

    /// The same wherever these are whole words.
    fn translated(&self, text: &str) -> String {
        self.replaced(text, |entry| entry.translation.as_deref().unwrap_or(&entry.word))
    }

    /// The only words in what stays are the units of numbers, as in "8 oz" or "16oz".
    fn with_units_translated(&self, text: &str) -> String {
        let mut is_behind_number = false;
        let parts = text.split(' ').map(|part| {
            let (number, unit) = part.split_at(part.find(char::is_alphabetic).unwrap_or(part.len()));
            let ends_with_digit = number.ends_with(char::is_numeric);
            let is_unit = if number.is_empty() { is_behind_number } else { ends_with_digit };
            is_behind_number = unit.is_empty() && ends_with_digit;
            let entry = self.entries.iter().find(|entry| is_unit && entry.word == unit);
            let translation = entry.and_then(|entry| entry.translation.as_deref());
            [number, translation.unwrap_or(unit)].concat()
        });
        parts.collect::<Vec<_>>().join(" ")
    }

    /// Whether there is a word in a text that the user wants to have translated.
    fn appear_in(&self, text: &str) -> bool {
        self.entries.iter().any(|entry| entry.translation.is_some() && text.contains(&entry.word))
    }

    /// Whether a text is nothing but these words.
    fn are_all_of(&self, text: &str) -> bool {
        self.replaced(text, |_| "").trim().is_empty()
    }

    /// With something else in place of every whole word.
    fn replaced(&self, text: &str, replacement: impl Fn(&Entry) -> &str) -> String {
        let (mut result, mut rest, mut last) = (String::with_capacity(text.len()), text, None);
        while let Some(first) = rest.chars().next() {
            let is_here = |entry: &&&Entry| {
                let word = entry.word.chars();
                let is_apart = |behind: &str| {
                    !is_joined(last, word.clone().next()) && !is_joined(word.clone().next_back(), behind.chars().next())
                };
                rest.strip_prefix(entry.word.as_str()).is_some_and(is_apart)
            };
            let length = match self.entries.iter().find(is_here) {
                Some(entry) => {
                    result += replacement(entry);
                    entry.word.len()
                }
                None => {
                    result.push(first);
                    first.len_utf8()
                }
            };
            last = rest[..length].chars().next_back();
            rest = &rest[length..];
        }
        result
    }
}

/// Whether two letters belong to the same word. Chinese and Japanese ones are words of their own.
fn is_joined(letter: Option<char>, next: Option<char>) -> bool {
    let is_part = |letter: char| letter.is_alphabetic() && !is_dense(letter);
    letter.is_some_and(is_part) && next.is_some_and(is_part)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{block, glossary};
    use crate::wording::Passage;
    use crate::wording::punctuation::tidied;

    fn made(text: &str, words: &GlossaryWords<'_>) -> Option<Passage> {
        Passage::all([&block(1, text, "en")], &words.kept()).remove(0)
    }

    fn completed(passage: &Passage, translation: &str, words: &GlossaryWords<'_>) -> String {
        passage.completed(&tidied(translation, "zh-Hant"), words).unwrap()
    }

    #[test]
    fn the_words_of_the_user_take_their_place() {
        let glossary = glossary(&[("Aurora", None), ("Aurora Cloud", Some("極光雲")), ("build", Some("建置"))]);
        let words = GlossaryWords::new(&glossary);
        let passage = made("Aurora Cloud shows every build of Aurora", &words).unwrap();
        assert_eq!(passage.marked, "⟦1⟧ shows every ⟦2⟧ of ⟦3⟧");
        assert_eq!(completed(&passage, "⟦1⟧ 顯示 ⟦3⟧ 的每次 ⟦2⟧", &words), "極光雲顯示Aurora的每次建置");
        assert_eq!(words.translated("build builds rebuild build."), "建置 builds rebuild 建置.");
        assert!(words.appear_in("a build") && !words.appear_in("Aurora"));
        // There is nothing left to translate in these.
        assert!(made("Aurora Cloud", &words).is_none() && made("https://example.com", &words).is_none());
    }

    /// A file, a command and an address may have one of these words in them.
    #[test]
    fn what_stays_keeps_its_words() {
        let glossary = glossary(&[("config", Some("設定")), ("build", Some("建置")), ("docs", Some("文件"))]);
        let words = GlossaryWords::new(&glossary);
        let text = "Open config.json and run `npm run build` to build https://example.com/docs/build";
        let passage = made(text, &words).unwrap();
        assert_eq!(passage.marked, "Open ⟦1⟧ and run ⟦2⟧ to ⟦3⟧");
        assert_eq!(
            completed(&passage, "打開 ⟦1⟧ 並用 ⟦2⟧ 來 ⟦3⟧", &words),
            "打開config.json並用`npm run build`來建置 https://example.com/docs/build"
        );
        assert_eq!(words.translated_in_kept("build 1,234"), "建置 1,234");
        assert_eq!(words.translated_in_kept("docs build"), "文件 建置");
    }

    /// A number and its unit are kept together.
    #[test]
    fn a_unit_is_a_word_as_well() {
        let glossary = glossary(&[("oz", Some("盎司"))]);
        let words = GlossaryWords::new(&glossary);
        let passage = made("Add 8 oz of milk and 16oz of water", &words).unwrap();
        assert_eq!(passage.marked, "Add ⟦1⟧ of milk and ⟦2⟧ of water");
        assert_eq!(completed(&passage, "加入 ⟦1⟧ 牛奶和 ⟦2⟧ 水", &words), "加入8 盎司牛奶和16盎司水");
        assert_eq!(words.translated_in_kept("16 GB 8 oz oz.txt"), "16 GB 8 盎司 oz.txt");
    }

    #[test]
    fn no_word_is_taken_apart() {
        let glossary = glossary(&[("Aurora Cloud", None), ("Cloud", Some("雲")), ("Air", Some("輕薄版"))]);
        let words = GlossaryWords::new(&glossary);
        assert_eq!(words.translated("Aurora Cloud in the Cloud"), "Aurora Cloud in the 雲");
        assert_eq!(made("Put the Air next to the Airtag", &words).unwrap().marked, "Put the ⟦1⟧ next to the Airtag");
    }

    #[test]
    fn signs_and_numbers_are_nothing_to_translate() {
        let glossary = glossary(&[("name", Some("名稱")), ("Aurora", Some("極光"))]);
        let words = GlossaryWords::new(&glossary);
        for text in ["name", "Aurora 2.0", "Aurora!", "Aurora name"] {
            assert!(words.are_everything(text), "{text}");
        }
        for text in ["return name", "Auroras", "Save", "2.0", ""] {
            assert!(!words.are_everything(text), "{text}");
        }
    }
}
