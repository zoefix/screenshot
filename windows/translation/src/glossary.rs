//! Words that the user wants to have translated in a certain way, or not at all.

use serde::{Deserialize, Serialize};

/// Every one of them goes to the model with each request.
const LIMIT: usize = 200;
/// In characters, of a word and of its translation.
const LONGEST: usize = 80;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    pub word: String,
    /// None keeps the word as it is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub translation: Option<String>,
}

/// In the order they were added. In the settings it is JSON in a text, as on all systems.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "Vec<Entry>", into = "Vec<Entry>")]
pub struct Glossary {
    entries: Vec<Entry>,
}

impl Glossary {
    /// Nothing for a text that makes no sense.
    pub fn read(text: &str) -> Self {
        serde_json::from_str(text).unwrap_or_default()
    }

    pub fn text(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// Adds a word, or changes what was said about it. Returns whether there was room and something to add.
    pub fn set(&mut self, word: &str, translation: Option<&str>) -> bool {
        let word = clean(word);
        if word.is_empty() {
            return false;
        }
        let translation = translation.map(clean).filter(|text| !text.is_empty() && *text != word);
        let known = self.entries.iter().position(|entry| entry.word.to_lowercase() == word.to_lowercase());
        let new = Entry { word, translation };
        match known {
            Some(index) => self.entries[index] = new,
            None if self.entries.len() < LIMIT => self.entries.push(new),
            None => return false,
        }
        true
    }

    pub fn remove(&mut self, word: &str) {
        self.entries.retain(|entry| entry.word != word);
    }
}

impl From<Vec<Entry>> for Glossary {
    fn from(entries: Vec<Entry>) -> Self {
        let mut glossary = Self::default();
        for Entry { word, translation } in entries {
            glossary.set(&word, translation.as_deref());
        }
        glossary
    }
}

impl From<Glossary> for Vec<Entry> {
    fn from(glossary: Glossary) -> Self {
        glossary.entries
    }
}

fn clean(text: &str) -> String {
    let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
    words.chars().take(LONGEST).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_each_word_once() {
        let mut glossary = Glossary::default();
        assert!(glossary.set(" Aurora ", None) && glossary.set("build", Some("版本")));
        assert!(glossary.set("aurora", Some("極光")) && !glossary.set("  ", Some("x")));
        assert_eq!(
            glossary.text(),
            r#"[{"word":"aurora","translation":"極光"},{"word":"build","translation":"版本"}]"#
        );
        glossary.remove("build");
        assert_eq!(Glossary::read(&glossary.text()), glossary);
        assert_eq!(glossary.entries().len(), 1);
    }

    #[test]
    fn a_text_that_makes_no_sense_is_an_empty_one() {
        assert_eq!(Glossary::read("hello"), Glossary::default());
        assert!(!Glossary::from(vec![Entry { word: "x".repeat(300), translation: None }]).entries()[0].word.is_empty());
    }
}
