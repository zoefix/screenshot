//! Decides what is shown of a key, and with that what anybody ever gets to know about it.
//!
//! Nothing in here can be printed for a report: none of these types has `Debug`, so that what somebody types never ends
//! up in one by mistake.

use screenshot_settings::ShownKeys;

// The numbers that Windows has for keys.
const SPACE: u16 = 0x20;
const ESCAPE: u16 = 0x1B;
const FUNCTION_KEYS: std::ops::RangeInclusive<u16> = 0x70..=0x87;

/// Keys that type nothing one could see, and what is printed on most keyboards. A space can be seen in a text, but not
/// in a shortcut.
const NAMES: [(u16, &str); 18] = [
    (0x08, "Backspace"),
    (0x09, "Tab"),
    (0x0D, "Enter"),
    (0x13, "Pause"),
    (ESCAPE, "Esc"),
    (SPACE, "Space"),
    (0x21, "PgUp"),
    (0x22, "PgDn"),
    (0x23, "End"),
    (0x24, "Home"),
    (0x25, "←"),
    (0x26, "↑"),
    (0x27, "→"),
    (0x28, "↓"),
    (0x2C, "PrtScn"),
    (0x2D, "Ins"),
    (0x2E, "Del"),
    (0x5D, "Menu"),
];

/// The keys that do nothing by themselves, as far as they are held down.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct Held {
    pub control: bool,
    pub alt: bool,
    pub shift: bool,
    pub windows: bool,
}

impl Held {
    /// What is printed on them, in the order in which Windows writes them.
    fn caps(self) -> Vec<String> {
        let all = [(self.windows, "Win"), (self.control, "Ctrl"), (self.alt, "Alt"), (self.shift, "Shift")];
        all.into_iter().filter(|(is_held, _)| *is_held).map(|(_, name)| name.to_owned()).collect()
    }

    /// With one of these a key does not type anything.
    fn is_strong(self) -> bool {
        self.control || self.alt || self.windows
    }
}

/// A key that has just gone down. Lives only until it is clear what of it is shown.
pub struct Press {
    pub key: u16,
    pub held: Held,
    /// One of the block with the numbers.
    pub is_on_pad: bool,
    /// What it types together with the keys that are held down.
    pub text: String,
    /// What is printed on it, if that is a letter, a digit or a sign.
    pub sign: Option<char>,
}

/// What a recording shows of a key.
#[derive(Clone, PartialEq, Eq)]
pub enum Stroke {
    /// Keys that were pressed together, such as Ctrl, Shift and P.
    Shortcut(Vec<String>),
    /// A single key that types nothing one could see.
    Key(String),
    Text(String),
}

fn name(key: u16) -> Option<String> {
    if FUNCTION_KEYS.contains(&key) {
        return Some(format!("F{}", key - FUNCTION_KEYS.start() + 1));
    }
    NAMES.iter().find(|(known, _)| *known == key).map(|(_, name)| (*name).to_owned())
}

/// Nothing when nothing of it is to be seen.
pub fn stroke(shown: ShownKeys, press: &Press) -> Option<Stroke> {
    if shown == ShownKeys::Off {
        return None;
    }
    let Press { key, held, .. } = *press;
    // Whoever holds Alt and types a number on the block writes the character with that number.
    if held.alt && !held.control && !held.windows && press.is_on_pad {
        return None;
    }
    let text: String = press.text.chars().filter(|letter| !letter.is_control()).collect();
    // On many keyboards the right Alt key counts as both, and types signs such as @.
    let is_sign = held.control && held.alt && !held.windows && !text.is_empty();
    let is_shortcut = FUNCTION_KEYS.contains(&key) || (held.is_strong() && !is_sign);
    if is_shortcut {
        let sign = || press.sign.filter(|sign| !sign.is_control() && !sign.is_whitespace());
        let last = name(key).or_else(|| sign().map(|sign| sign.to_uppercase().collect()))?;
        return Some(Stroke::Shortcut(held.caps().into_iter().chain([last]).collect()));
    }
    if key == ESCAPE {
        return name(key).map(Stroke::Key);
    }
    if shown != ShownKeys::All {
        return None;
    }
    match name(key).filter(|_| key != SPACE) {
        Some(name) if held.shift => Some(Stroke::Shortcut(held.caps().into_iter().chain([name]).collect())),
        Some(name) => Some(Stroke::Key(name)),
        None => (!text.is_empty()).then_some(Stroke::Text(text)),
    }
}

/// The keys that are held down by themselves, if one of them is among them that usually has another key follow.
pub fn waiting(shown: ShownKeys, held: Held) -> Vec<String> {
    if shown != ShownKeys::Off && held.is_strong() { held.caps() } else { Vec::new() }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Held = Held { control: false, alt: false, shift: false, windows: false };
    const CONTROL: Held = Held { control: true, ..NONE };
    const ALT: Held = Held { alt: true, ..NONE };
    const SHIFT: Held = Held { shift: true, ..NONE };
    const RIGHT_ALT: Held = Held { control: true, alt: true, ..NONE };

    fn press(key: u16, held: Held, text: &str, sign: Option<char>) -> Press {
        Press { key, held, is_on_pad: false, text: text.to_owned(), sign }
    }

    fn shortcut(caps: &[&str]) -> Option<Stroke> {
        Some(Stroke::Shortcut(caps.iter().map(|&cap| cap.to_owned()).collect()))
    }

    #[test]
    fn what_is_typed_shows_only_when_all_keys_do() {
        for (key, held, text, sign) in
            [(0x41, NONE, "a", 'a'), (0x41, SHIFT, "A", 'a'), (0x31, SHIFT, "!", '1'), (0x51, RIGHT_ALT, "@", 'q')]
        {
            let press = press(key, held, text, Some(sign));
            assert!(stroke(ShownKeys::All, &press) == Some(Stroke::Text(text.to_owned())), "{text}");
            assert!(stroke(ShownKeys::Shortcuts, &press).is_none(), "{text} is something that was typed");
            assert!(stroke(ShownKeys::Off, &press).is_none());
        }
    }

    #[test]
    fn keys_that_type_nothing_belong_to_the_typing_as_well() {
        for (key, held, all) in [
            (0x0D, NONE, Some(Stroke::Key("Enter".into()))),
            (0x08, NONE, Some(Stroke::Key("Backspace".into()))),
            (0x25, SHIFT, shortcut(&["Shift", "←"])),
            (SPACE, NONE, Some(Stroke::Text(" ".into()))),
        ] {
            let press = press(key, held, if key == SPACE { " " } else { "\r" }, None);
            assert!(stroke(ShownKeys::All, &press) == all);
            assert!(stroke(ShownKeys::Shortcuts, &press).is_none());
        }
    }

    #[test]
    fn shortcuts_show_what_is_printed_on_the_keys() {
        let both = Held { shift: true, ..CONTROL };
        for (pressed, caps) in [
            (press(0x43, CONTROL, "\u{3}", Some('c')), &["Ctrl", "C"][..]),
            (press(0x50, both, "\u{10}", Some('p')), &["Ctrl", "Shift", "P"]),
            (press(0x46, ALT, "f", Some('f')), &["Alt", "F"]),
            (press(0x25, ALT, "", None), &["Alt", "←"]),
            (press(SPACE, CONTROL, " ", Some(' ')), &["Ctrl", "Space"]),
            (press(0x53, Held { windows: true, ..SHIFT }, "S", Some('s')), &["Win", "Shift", "S"]),
            (press(0x74, NONE, "", None), &["F5"]),
            (press(0x2E, RIGHT_ALT, "", None), &["Ctrl", "Alt", "Del"]),
            (press(0xDE, CONTROL, "", Some('ä')), &["Ctrl", "Ä"]),
        ] {
            for shown in [ShownKeys::Shortcuts, ShownKeys::All] {
                assert!(stroke(shown, &pressed) == shortcut(caps), "{caps:?}");
            }
        }
        for shown in [ShownKeys::Shortcuts, ShownKeys::All] {
            assert!(stroke(shown, &press(ESCAPE, NONE, "\u{1b}", None)) == Some(Stroke::Key("Esc".into())));
        }
    }

    #[test]
    fn a_character_typed_by_its_number_stays_unseen() {
        for (key, held, is_seen) in [(0x66, ALT, false), (0x24, ALT, false), (0x66, CONTROL, true)] {
            let press = Press { is_on_pad: true, ..press(key, held, "", Some('6')) };
            assert!(stroke(ShownKeys::All, &press).is_some() == is_seen);
            assert!(stroke(ShownKeys::Shortcuts, &press).is_some() == is_seen);
        }
    }

    #[test]
    fn keys_that_nobody_can_name_show_nothing() {
        assert!(stroke(ShownKeys::All, &press(0xAF, NONE, "", None)).is_none());
        assert!(stroke(ShownKeys::All, &press(0xAF, CONTROL, "", None)).is_none());
    }

    #[test]
    fn shift_alone_waits_for_nothing() {
        assert!(waiting(ShownKeys::All, SHIFT).is_empty());
        assert!(waiting(ShownKeys::Off, CONTROL).is_empty());
        assert_eq!(waiting(ShownKeys::Shortcuts, Held { shift: true, ..CONTROL }), ["Ctrl", "Shift"]);
    }
}
