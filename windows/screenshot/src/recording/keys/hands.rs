//! Which keys are held down, from what the keyboard says about each of them, one after the other. Somebody who asks the
//! system later gets to know how it is then, and a fast typist has let go of Ctrl by that time.

use super::stroke::Held;

// The numbers that Windows has for these keys.
const SHIFT: u16 = 0x10;
const CONTROL: u16 = 0x11;
const ALT: u16 = 0x12;
const CAPS_LOCK: u16 = 0x14;
const WINDOWS: [u16; 2] = [0x5B, 0x5C];

/// What is new about the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum News {
    /// A key has gone down that is more than one of those that are held.
    Pressed,
    /// The keys that are held down have changed.
    Held,
}

#[derive(Default)]
pub struct Hands {
    held: Held,
    has_caps_lock: bool,
    /// The one that has gone down last. As long as it is down the keyboard says so again and again.
    last: Option<u16>,
}

impl Hands {
    pub fn new(has_caps_lock: bool) -> Self {
        Self { has_caps_lock, ..Self::default() }
    }

    pub fn held(&self) -> Held {
        self.held
    }

    pub fn has_caps_lock(&self) -> bool {
        self.has_caps_lock
    }

    /// Nothing for a key that goes up or only repeats itself.
    pub fn take(&mut self, key: u16, is_down: bool) -> Option<News> {
        let before = self.held;
        match key {
            SHIFT => self.held.shift = is_down,
            CONTROL => self.held.control = is_down,
            ALT => self.held.alt = is_down,
            _ if WINDOWS.contains(&key) => self.held.windows = is_down,
            _ => {
                let is_repeated = is_down && self.last == Some(key);
                if is_down {
                    self.last = Some(key);
                } else if self.last == Some(key) {
                    self.last = None;
                }
                self.has_caps_lock ^= key == CAPS_LOCK && is_down && !is_repeated;
                return (is_down && !is_repeated).then_some(News::Pressed);
            }
        }
        (self.held != before).then_some(News::Held)
    }

    /// The system knows better once everything was heard: it does not tell about keys that go up while the computer is
    /// locked. `is_down` says whether a key is down right now.
    pub fn compare(&mut self, is_down: impl Fn(u16) -> bool) {
        let Held { control, alt, shift, windows } = self.held;
        self.held = Held {
            control: control && is_down(CONTROL),
            alt: alt && is_down(ALT),
            shift: shift && is_down(SHIFT),
            windows: windows && WINDOWS.into_iter().any(is_down),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: u16 = 0x41;

    #[test]
    fn a_key_counts_once_however_long_it_is_down() {
        let mut hands = Hands::default();
        assert_eq!(hands.take(A, true), Some(News::Pressed));
        assert_eq!(hands.take(A, true), None);
        assert_eq!(hands.take(A, false), None);
        assert_eq!(hands.take(A, true), Some(News::Pressed));
    }

    #[test]
    fn knows_what_was_held_when_a_key_went_down() {
        let mut hands = Hands::default();
        assert_eq!(hands.take(CONTROL, true), Some(News::Held));
        assert_eq!(hands.take(CONTROL, true), None, "it repeats itself");
        assert_eq!(hands.take(A, true), Some(News::Pressed));
        assert!(hands.held() == Held { control: true, ..Held::default() });
        assert_eq!(hands.take(CONTROL, false), Some(News::Held));
        assert!(hands.held() == Held::default());
    }

    #[test]
    fn caps_lock_changes_when_it_goes_down() {
        let mut hands = Hands::new(true);
        hands.take(CAPS_LOCK, true);
        assert!(!hands.has_caps_lock());
        hands.take(CAPS_LOCK, true);
        hands.take(CAPS_LOCK, false);
        assert!(!hands.has_caps_lock());
        hands.take(CAPS_LOCK, true);
        assert!(hands.has_caps_lock());
    }

    #[test]
    fn forgets_keys_that_went_up_while_nobody_could_hear_it() {
        let mut hands = Hands::default();
        hands.take(WINDOWS[0], true);
        hands.take(SHIFT, true);
        hands.compare(|key| key == SHIFT);
        assert!(hands.held() == Held { shift: true, ..Held::default() });
    }
}
