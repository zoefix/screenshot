//! What there is to read about the keyboard at one moment: the last shortcut, or what is being typed.

use super::stroke::Stroke;

/// Longer than this is no longer read, only seen.
const LIMIT: usize = 24;

// As with the strokes, there is no `Debug`.
#[derive(Clone, PartialEq, Eq)]
pub enum Part {
    Text(String),
    /// Keys next to each other, and how often they were pressed one after the other.
    Keys {
        caps: Vec<String>,
        count: u32,
    },
}

impl Part {
    /// How much room it takes, a key as much as a letter.
    fn length(&self) -> usize {
        match self {
            Self::Text(text) => text.chars().count(),
            Self::Keys { caps, .. } => caps.len(),
        }
    }
}

#[derive(Default)]
pub struct Line {
    parts: Vec<Part>,
    /// It stands alone. What is typed goes on.
    is_shortcut: bool,
}

impl Line {
    pub fn parts(&self) -> &[Part] {
        &self.parts
    }

    pub fn is_empty(&self) -> bool {
        self.parts.is_empty()
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn add(&mut self, stroke: Stroke) {
        match stroke {
            Stroke::Shortcut(caps) => {
                if !(self.is_shortcut && self.count_up(&caps)) {
                    self.parts = vec![Part::Keys { caps, count: 1 }];
                    self.is_shortcut = true;
                }
            }
            Stroke::Key(name) => {
                self.begin_typing();
                let caps = vec![name];
                if !self.count_up(&caps) {
                    self.parts.push(Part::Keys { caps, count: 1 });
                }
            }
            Stroke::Text(text) => {
                self.begin_typing();
                match self.parts.last_mut() {
                    Some(Part::Text(before)) => before.push_str(&text),
                    _ => self.parts.push(Part::Text(text)),
                }
            }
        }
        self.shorten();
    }

    fn begin_typing(&mut self) {
        if self.is_shortcut {
            self.clear();
        }
    }

    /// The same keys again are counted instead of shown twice.
    fn count_up(&mut self, wanted: &[String]) -> bool {
        match self.parts.last_mut() {
            Some(Part::Keys { caps, count }) if *caps == wanted => {
                *count += 1;
                true
            }
            _ => false,
        }
    }

    /// The oldest goes first.
    fn shorten(&mut self) {
        while !self.is_shortcut && self.parts.iter().map(Part::length).sum::<usize>() > LIMIT {
            match self.parts.first_mut() {
                Some(Part::Text(text)) if text.chars().nth(1).is_some() => {
                    text.remove(0);
                }
                _ => {
                    self.parts.remove(0);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(text: &str) -> Part {
        Part::Text(text.to_owned())
    }

    fn keys(caps: &[&str], count: u32) -> Part {
        Part::Keys { caps: caps.iter().map(|&cap| cap.to_owned()).collect(), count }
    }

    fn line(strokes: &[Stroke]) -> Line {
        let mut line = Line::default();
        strokes.iter().cloned().for_each(|stroke| line.add(stroke));
        line
    }

    fn typed(text: &str) -> Stroke {
        Stroke::Text(text.to_owned())
    }

    fn shortcut(caps: &[&str]) -> Stroke {
        Stroke::Shortcut(caps.iter().map(|&cap| cap.to_owned()).collect())
    }

    #[test]
    fn typing_goes_on_and_a_shortcut_stands_alone() {
        let line = line(&[typed("a"), typed("b"), Stroke::Key("Enter".into()), typed("c")]);
        assert!(line.parts() == [text("ab"), keys(&["Enter"], 1), text("c")]);
        let copied = self::line(&[typed("a"), shortcut(&["Ctrl", "C"])]);
        assert!(copied.parts() == [keys(&["Ctrl", "C"], 1)]);
        let after = self::line(&[shortcut(&["Ctrl", "C"]), typed("a")]);
        assert!(after.parts() == [text("a")]);
    }

    #[test]
    fn the_same_keys_again_are_counted() {
        let undone = line(&[shortcut(&["Ctrl", "Z"]), shortcut(&["Ctrl", "Z"]), shortcut(&["Ctrl", "Z"])]);
        assert!(undone.parts() == [keys(&["Ctrl", "Z"], 3)]);
        let back = Stroke::Key("Backspace".into());
        let deleted = line(&[typed("ab"), back.clone(), back]);
        assert!(deleted.parts() == [text("ab"), keys(&["Backspace"], 2)]);
        let others = line(&[shortcut(&["Ctrl", "Z"]), shortcut(&["Ctrl", "Y"])]);
        assert!(others.parts() == [keys(&["Ctrl", "Y"], 1)]);
    }

    #[test]
    fn the_oldest_goes_first() {
        let long = line(&[typed(&"字".repeat(30))]);
        assert!(long.parts() == [text(&"字".repeat(LIMIT))]);
        let mixed = line(&[typed("ab"), Stroke::Key("Tab".into()), typed(&"x".repeat(LIMIT - 1))]);
        assert!(mixed.parts() == [keys(&["Tab"], 1), text(&"x".repeat(LIMIT - 1))]);
        let many = shortcut(&["Ctrl"; LIMIT + 5]);
        assert!(line(&[many]).parts().len() == 1, "a shortcut is always shown as a whole");
    }

    #[test]
    fn nothing_is_left_afterwards() {
        let mut line = line(&[typed("secret")]);
        line.clear();
        assert!(line.is_empty());
    }
}
