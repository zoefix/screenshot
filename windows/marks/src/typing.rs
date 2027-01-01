//! A text while it is being typed: its letters, the caret, what is selected, and what an input method has not decided yet.
//! Places are counted in bytes of the text and always lie between two characters as people see them; where those are is for
//! the caller to say, because only the font of the platform knows.

use std::ops::Range;

/// Longer texts do not belong on a picture.
const LONGEST: usize = 20_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    Character,
    Word,
    /// To the beginning or the end of everything.
    All,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Typing {
    text: String,
    caret: usize,
    /// The other end of what is selected.
    anchor: usize,
    /// What the input method shows, which takes the place of nothing yet, and where the caret is in it.
    composition: Option<(String, usize)>,
}

impl Typing {
    /// Everything is selected, so that typing replaces it.
    pub fn new(text: &str) -> Self {
        let text = tidy(text);
        Self { caret: text.len(), anchor: 0, text, composition: None }
    }

    /// What has been decided.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// What is on the screen, with the letters that the input method is still asking about.
    pub fn shown(&self) -> String {
        let mut shown = self.text.clone();
        if let Some((letters, _)) = &self.composition {
            shown.replace_range(self.selected(), letters);
        }
        shown
    }

    /// The caret within what is shown.
    pub fn caret(&self) -> usize {
        match &self.composition {
            Some((_, caret)) => self.selected().start + caret,
            None => self.caret,
        }
    }

    /// What is selected within what is shown. Empty while an input method is at work.
    pub fn selected(&self) -> Range<usize> {
        self.caret.min(self.anchor)..self.caret.max(self.anchor)
    }

    /// The letters of the input method within what is shown.
    pub fn composing(&self) -> Option<Range<usize>> {
        let start = self.selected().start;
        self.composition.as_ref().map(|(letters, _)| start..start + letters.len())
    }

    /// Takes the place of what is selected. Returns false when there is no room for it.
    pub fn insert(&mut self, letters: &str) -> bool {
        self.composition = None;
        let letters = tidy(letters);
        let selected = self.selected();
        if self.text.len() - selected.len() + letters.len() > LONGEST {
            return false;
        }
        self.text.replace_range(selected.clone(), &letters);
        self.caret = selected.start + letters.len();
        self.anchor = self.caret;
        true
    }

    /// `caret` counts bytes of the letters. Nothing at all ends it.
    pub fn compose(&mut self, letters: &str, caret: usize) {
        let caret = letters.floor_char_boundary(caret.min(letters.len()));
        self.composition = (!letters.is_empty()).then(|| (letters.to_owned(), caret));
    }

    pub fn is_composing(&self) -> bool {
        self.composition.is_some()
    }

    /// `stops` are all places where the caret may be, in order.
    pub fn delete(&mut self, is_forward: bool, step: Step, stops: &[usize]) {
        if self.selected().is_empty() {
            self.caret = self.neighbor(is_forward, step, stops);
        }
        self.insert("");
    }

    pub fn walk(&mut self, is_forward: bool, step: Step, is_selecting: bool, stops: &[usize]) {
        let selected = self.selected();
        self.caret = if !is_selecting && !selected.is_empty() && step == Step::Character {
            if is_forward { selected.end } else { selected.start }
        } else {
            self.neighbor(is_forward, step, stops)
        };
        if !is_selecting {
            self.anchor = self.caret;
        }
    }

    /// For the pointer, for other lines and for the ends of a line.
    pub fn put(&mut self, caret: usize, is_selecting: bool) {
        self.caret = self.text.floor_char_boundary(caret.min(self.text.len()));
        if !is_selecting {
            self.anchor = self.caret;
        }
    }

    pub fn select_all(&mut self) {
        (self.anchor, self.caret) = (0, self.text.len());
    }

    /// The word, or whatever else is between two spaces, at a place.
    pub fn select_word(&mut self, at: usize) {
        let at = self.text.floor_char_boundary(at.min(self.text.len()));
        let kind = self.text[at..].chars().next().or_else(|| self.text[..at].chars().next_back()).map(Kind::of);
        let Some(kind) = kind else { return };
        let same = |letter: &char| Kind::of(*letter) == kind;
        let before: usize = self.text[..at].chars().rev().take_while(same).map(char::len_utf8).sum();
        let after: usize = self.text[at..].chars().take_while(same).map(char::len_utf8).sum();
        (self.anchor, self.caret) = (at - before, at + after);
    }

    /// What goes to the clipboard.
    pub fn copied(&self) -> &str {
        &self.text[self.selected()]
    }

    fn neighbor(&self, is_forward: bool, step: Step, stops: &[usize]) -> usize {
        let end = self.text.len();
        match (step, is_forward) {
            (Step::All, true) => end,
            (Step::All, false) => 0,
            (Step::Character, true) => stops.iter().copied().find(|&stop| stop > self.caret).unwrap_or(end).min(end),
            (Step::Character, false) => stops.iter().copied().rev().find(|&stop| stop < self.caret).unwrap_or(0),
            (Step::Word, true) => {
                let rest = &self.text[self.caret..];
                let word = rest.find(|letter| Kind::of(letter) == Kind::Space).unwrap_or(rest.len());
                let space = rest[word..].find(|letter| Kind::of(letter) != Kind::Space).unwrap_or(rest.len() - word);
                self.caret + word + space
            }
            (Step::Word, false) => {
                let before = self.text[..self.caret].trim_end();
                let start = before.rfind(|letter| Kind::of(letter) == Kind::Space);
                start.map_or(0, |at| at + before[at..].chars().next().map_or(1, char::len_utf8))
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Space,
    Letter,
    Other,
}

impl Kind {
    fn of(letter: char) -> Self {
        match letter {
            letter if letter.is_whitespace() => Self::Space,
            letter if letter.is_alphanumeric() || letter == '_' => Self::Letter,
            _ => Self::Other,
        }
    }
}

/// Lines end with a line feed, and nothing else is no letter.
fn tidy(text: &str) -> String {
    let text = text.replace("\r\n", "\n").replace('\r', "\n");
    text.chars().filter(|&letter| letter == '\n' || letter == '\t' || !letter.is_control()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// As if every character of Unicode were one that people see.
    fn stops(typing: &Typing) -> Vec<usize> {
        typing.text().char_indices().map(|(at, _)| at).chain([typing.text().len()]).collect()
    }

    fn walked(typing: &mut Typing, is_forward: bool, step: Step, is_selecting: bool) -> Range<usize> {
        let stops = stops(typing);
        typing.walk(is_forward, step, is_selecting, &stops);
        typing.selected()
    }

    #[test]
    fn typing_replaces_what_is_selected() {
        let mut typing = Typing::new("old");
        assert!(typing.insert("新的"));
        assert_eq!((typing.text(), typing.caret()), ("新的", 6));
        walked(&mut typing, false, Step::Character, true);
        typing.insert("x");
        assert_eq!(typing.text(), "新x");
        let known = stops(&typing);
        typing.delete(false, Step::Character, &known);
        let known = stops(&typing);
        typing.delete(false, Step::Character, &known);
        typing.delete(false, Step::Character, &[0]);
        assert_eq!((typing.text(), typing.caret()), ("", 0));
    }

    #[test]
    fn an_input_method_shows_letters_before_they_count() {
        let mut typing = Typing::new("");
        typing.insert("ab");
        typing.put(1, false);
        typing.compose("ㄋㄧˇ", 6);
        assert_eq!((typing.shown().as_str(), typing.text()), ("aㄋㄧˇb", "ab"));
        assert_eq!((typing.caret(), typing.composing()), (7, Some(1..9)));
        typing.insert("你");
        assert_eq!((typing.text(), typing.caret(), typing.composing()), ("a你b", 4, None));
        typing.compose("x", 1);
        typing.compose("", 0);
        assert!(!typing.is_composing());
        // While letters are in question, they cover what was selected.
        typing.select_all();
        typing.compose("z", 1);
        assert_eq!(typing.shown(), "z");
    }

    #[test]
    fn walks_by_characters_words_and_to_the_ends() {
        let mut typing = Typing::new("one  two three");
        typing.put(0, false);
        assert_eq!(walked(&mut typing, true, Step::Word, false), 5..5);
        assert_eq!(walked(&mut typing, true, Step::Word, true), 5..9);
        assert_eq!(walked(&mut typing, true, Step::Character, false), 9..9, "to the end of what was selected");
        assert_eq!(walked(&mut typing, false, Step::Word, false), 5..5);
        assert_eq!(walked(&mut typing, false, Step::Word, false), 0..0);
        assert_eq!(walked(&mut typing, true, Step::All, true), 0..14);
        assert_eq!(walked(&mut typing, false, Step::Character, false), 0..0);
        assert_eq!(walked(&mut typing, false, Step::Character, false), 0..0);
    }

    #[test]
    fn selects_words_and_copies_them() {
        let mut typing = Typing::new("say hello_1, 你好");
        typing.select_word(6);
        assert_eq!(typing.copied(), "hello_1");
        typing.select_word(11);
        assert_eq!(typing.copied(), ",");
        typing.select_word(100);
        assert_eq!(typing.copied(), "你好");
        let mut empty = Typing::new("");
        empty.select_word(3);
        assert_eq!(empty.copied(), "");
    }

    #[test]
    fn takes_lines_from_anywhere_and_not_too_many() {
        assert_eq!(Typing::new("a\r\nb\rc\u{7}\u{0}").text(), "a\nb\nc");
        let mut typing = Typing::new("");
        assert!(typing.insert(&"x".repeat(LONGEST)));
        assert!(!typing.insert("y"));
        typing.select_all();
        assert!(typing.insert("y"));
        // A place inside of a character is moved to its beginning.
        typing.insert("你");
        typing.put(2, false);
        assert_eq!(typing.caret(), 1);
    }
}
