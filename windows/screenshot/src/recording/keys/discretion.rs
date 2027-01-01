//! Keeps what goes into a password field from ever being shown.
//!
//! Only the system knows whether the keyboard is in such a field, and it takes a moment to answer. So a letter waits
//! until somebody has looked after it was typed, and it is shown only if the look before it has found an ordinary field
//! as well. As soon as the keyboard may have gone elsewhere, nothing counts that was known before.

use super::stroke::Stroke;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Field {
    /// Nobody has looked yet since the keyboard has come here.
    Unknown,
    Ordinary,
    Password,
}

/// Somebody has to find out where the keyboard is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Look {
    /// The answer comes with the same one.
    pub number: u32,
    /// The program in front may still be on its way to the next field, so it gets a moment for that.
    pub is_patient: bool,
}

pub struct Discretion {
    field: Field,
    /// The last look that was asked for, and the first one that counts.
    last: u32,
    first: u32,
    /// What was typed, and the look that it waits for. Nothing stays here for longer than that takes.
    waiting: Vec<(u32, Stroke)>,
}

/// Whether a key may take the keyboard to another field.
fn leads_elsewhere(stroke: &Stroke) -> bool {
    match stroke {
        Stroke::Shortcut(_) => true,
        Stroke::Key(name) => matches!(name.as_str(), "Tab" | "Enter" | "Esc"),
        Stroke::Text(_) => false,
    }
}

impl Discretion {
    pub fn new() -> Self {
        Self { field: Field::Unknown, last: 0, first: 0, waiting: Vec::new() }
    }

    fn ask(&mut self, is_patient: bool) -> Look {
        self.last = self.last.wrapping_add(1);
        Look { number: self.last, is_patient }
    }

    /// The keyboard may be somewhere else now. `has_arrived` is true if the system says so, and false if somebody has
    /// only done something that may lead there.
    pub fn doubt(&mut self, has_arrived: bool) -> Look {
        self.waiting.clear();
        self.field = Field::Unknown;
        let look = self.ask(!has_arrived);
        self.first = look.number;
        look
    }

    /// A key was pressed. Returns what can be shown of it at once, and the look that is necessary now.
    pub fn take(&mut self, stroke: Stroke) -> (Option<Stroke>, Option<Look>) {
        let leads_elsewhere = leads_elsewhere(&stroke);
        let shown = match (self.field, stroke) {
            (Field::Ordinary, Stroke::Text(text)) => {
                let look = self.ask(false);
                self.waiting.push((look.number, Stroke::Text(text)));
                return (None, Some(look));
            }
            // Nobody has missed anything, but it may be another field by now.
            (Field::Password, Stroke::Text(_)) => return (None, Some(self.ask(false))),
            // A shortcut is nothing that anybody types. In a password field it is nobody's business all the same.
            (Field::Ordinary, stroke) | (Field::Unknown, stroke @ Stroke::Shortcut(_)) => Some(stroke),
            _ => None,
        };
        (shown, leads_elsewhere.then(|| self.doubt(false)))
    }

    /// Somebody has looked. Returns what can be shown now.
    pub fn hear(&mut self, number: u32, is_ordinary: bool) -> Vec<Stroke> {
        if number < self.first {
            // That was about the field before.
            return Vec::new();
        }
        self.field = if is_ordinary { Field::Ordinary } else { Field::Password };
        if !is_ordinary {
            self.waiting.clear();
        }
        self.waiting.extract_if(.., |(wanted, _)| *wanted <= number).map(|(_, stroke)| stroke).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(text: &str) -> Stroke {
        Stroke::Text(text.to_owned())
    }

    fn key(name: &str) -> Stroke {
        Stroke::Key(name.to_owned())
    }

    fn copy() -> Stroke {
        Stroke::Shortcut(vec!["Ctrl".to_owned(), "C".to_owned()])
    }

    /// In a field of which somebody knows already that it is an ordinary one.
    fn in_ordinary_field() -> Discretion {
        let mut discretion = Discretion::new();
        let look = discretion.doubt(false);
        assert!(look.is_patient && discretion.hear(look.number, true).is_empty());
        discretion
    }

    #[test]
    fn shows_nothing_before_anybody_has_looked() {
        let mut discretion = Discretion::new();
        let look = discretion.doubt(true);
        let (shown, _) = discretion.take(text("a"));
        assert!(shown.is_none());
        assert!(discretion.take(key("Backspace")).0.is_none());
        assert!(discretion.hear(look.number, true).is_empty(), "what was typed before that stays unseen");
    }

    #[test]
    fn a_letter_is_shown_once_somebody_has_looked_after_it() {
        let mut discretion = in_ordinary_field();
        let (shown, look) = discretion.take(text("a"));
        assert!(shown.is_none());
        let (_, next) = discretion.take(text("b"));
        assert!(discretion.hear(look.unwrap().number, true) == [text("a")]);
        assert!(discretion.hear(next.unwrap().number, true) == [text("b")]);
    }

    #[test]
    fn a_later_look_is_good_for_everything_before_it() {
        let mut discretion = in_ordinary_field();
        discretion.take(text("a"));
        let (_, look) = discretion.take(text("b"));
        assert!(discretion.hear(look.unwrap().number, true) == [text("a"), text("b")]);
    }

    #[test]
    fn nothing_of_a_password_is_ever_shown() {
        // A web page has put the keyboard into the next field, and nobody has heard of it.
        let mut discretion = in_ordinary_field();
        let (_, first) = discretion.take(text("s"));
        let (_, second) = discretion.take(text("e"));
        assert!(discretion.hear(first.unwrap().number, false).is_empty());
        assert!(discretion.hear(second.unwrap().number, false).is_empty());
        for stroke in [text("c"), key("Backspace"), copy(), key("Enter")] {
            assert!(discretion.take(stroke).0.is_none());
            let look = discretion.take(text("r")).1;
            look.iter().for_each(|look| assert!(discretion.hear(look.number, false).is_empty()));
        }
    }

    #[test]
    fn what_was_known_does_not_count_in_the_next_field() {
        let mut discretion = in_ordinary_field();
        let (_, old) = discretion.take(text("a"));
        let (shown, look) = discretion.take(key("Tab"));
        assert!(shown == Some(key("Tab")), "that still belongs to the ordinary field");
        assert!(look.unwrap().is_patient);
        assert!(discretion.take(text("s")).0.is_none());
        assert!(discretion.hear(old.unwrap().number, true).is_empty(), "somebody has looked too early");
        assert!(discretion.take(text("e")).0.is_none());
        assert!(discretion.hear(look.unwrap().number, false).is_empty());
    }

    #[test]
    fn a_field_in_between_does_not_go_unnoticed() {
        // The page has put the keyboard into a password field and out of it again, before anybody could look.
        let mut discretion = in_ordinary_field();
        let (_, look) = discretion.take(text("s"));
        let moved = discretion.doubt(true);
        assert!(!moved.is_patient, "it is there already");
        assert!(discretion.hear(look.unwrap().number, true).is_empty());
        assert!(discretion.hear(moved.number, true).is_empty());
    }

    #[test]
    fn goes_on_as_soon_as_the_password_is_done() {
        let mut discretion = in_ordinary_field();
        let look = discretion.doubt(true);
        discretion.hear(look.number, false);
        let (shown, look) = discretion.take(key("Enter"));
        assert!(shown.is_none());
        discretion.hear(look.unwrap().number, true);
        let (_, look) = discretion.take(text("a"));
        assert!(discretion.hear(look.unwrap().number, true) == [text("a")]);
    }

    #[test]
    fn shortcuts_can_be_seen_unless_a_password_is_typed() {
        let mut discretion = Discretion::new();
        assert!(discretion.take(copy()).0 == Some(copy()), "nobody types that");
        let look = discretion.doubt(true);
        discretion.hear(look.number, true);
        assert!(discretion.take(copy()).0 == Some(copy()));
        let look = discretion.doubt(true);
        discretion.hear(look.number, false);
        assert!(discretion.take(copy()).0.is_none());
    }
}
