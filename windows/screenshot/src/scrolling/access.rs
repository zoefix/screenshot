//! The panel for a long image without a mouse, and for those who cannot see it.

use screenshot_access::{Deed, Item, Role, Scene};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY, SendInput, VIRTUAL_KEY, VK_DOWN, VK_END,
    VK_HOME, VK_LEFT, VK_NEXT, VK_PRIOR, VK_RIGHT, VK_UP,
};
use windows::core::Result;

use super::face::{Button, Look};
use super::panel::Panel;
use super::state::{State, grouped};
use crate::access::{kind_of, number, place, place_of};
use crate::canvas::Easel;
use crate::geometry::Point;
use crate::keyboard;
use crate::texts;

const BUTTONS: [Button; 4] = [Button::Play, Button::Direction, Button::Done, Button::Cancel];
const BUTTON: u8 = 1;
const WORDS: u8 = 2;
const LENGTH: u8 = 3;

impl Look {
    fn is_usable(&self, button: Button) -> bool {
        !self.is_finishing || button == Button::Cancel
    }
}

/// The next one that is of use, around both ends. Play comes first, because Space presses that without any other.
fn next(from: Option<Button>, is_forward: bool, is_usable: impl Fn(Button) -> bool) -> Option<Button> {
    let usable: Vec<Button> = BUTTONS.into_iter().filter(|button| is_usable(*button)).collect();
    let now = from.and_then(|button| usable.iter().position(|known| *known == button));
    let index = match (now, is_forward) {
        (Some(now), true) => (now + 1) % usable.len(),
        (Some(now), false) => (now + usable.len() - 1) % usable.len(),
        (None, true) => 0,
        (None, false) => usable.len().checked_sub(1)?,
    };
    usable.get(index).copied()
}

impl Panel {
    /// So that the keys do something here, until somebody clicks into the page.
    pub fn take_keyboard(&self) {
        keyboard::borrow(self.window());
    }

    /// The button that Space presses.
    pub fn button_for_space(&self) -> Option<Button> {
        let look = self.look.as_ref()?;
        Some(self.focused.unwrap_or(Button::Play)).filter(|button| look.is_usable(*button))
    }

    pub fn step(&mut self, easel: &Easel, state: &State, is_forward: bool) -> Result<()> {
        let Some(look) = self.look else { return Ok(()) };
        let button = next(self.focused, is_forward, |button| look.is_usable(button));
        self.focus(easel, state, button)
    }

    /// Puts the keyboard on a button, or takes it away.
    pub fn focus(&mut self, easel: &Easel, state: &State, button: Option<Button>) -> Result<()> {
        if self.focused == button {
            return Ok(());
        }
        self.focused = button;
        self.show(easel, state)
    }

    /// Tells whoever listens what is on it.
    pub fn describe(&self) {
        self.touch.tell(|| {
            let (Some(look), Some(focused)) = (&self.look, self.button_for_space().or(Some(Button::Cancel))) else {
                return Scene::default();
            };
            let whole = place(self.place(), Point::default());
            let words = Item::new(number(WORDS, 0), Role::Text, look.words, whole);
            let buttons = BUTTONS.into_iter().enumerate().map(|(index, button)| self.item(index, button, look));
            let length = look.length.map(|length| {
                let length = texts::SCROLL_LENGTH.with(&grouped(length));
                Item::new(number(LENGTH, 0), Role::Text, length, whole).quiet()
            });
            let focus = BUTTONS.iter().position(|button| *button == focused).map(|index| number(BUTTON, index));
            let items = [words.quiet()].into_iter().chain(buttons).chain(length).collect();
            Scene::new(items, focus.filter(|_| self.touch.has_keyboard()))
        });
    }

    fn item(&self, index: usize, button: Button, look: &Look) -> Item {
        let layout = &look.layout;
        let (name, key, spot) = match button {
            Button::Play if look.is_playing => (texts::SCROLL_AUTO_PAUSE, texts::KEY_SPACE.get(), layout.play),
            Button::Play => (texts::SCROLL_AUTO_START, texts::KEY_SPACE.get(), layout.play),
            Button::Direction => (texts::SCROLL_TURN, "", layout.direction),
            Button::Done => (texts::ACTION_DONE, "Enter", layout.done),
            Button::Cancel => (texts::CANCEL, "Esc", layout.cancel),
        };
        let direction = if look.is_sideways { texts::SCROLL_SIDEWAYS } else { texts::SCROLL_DOWN };
        let value = if button == Button::Direction { direction.get() } else { "" };
        let spot = place_of(spot, self.place().origin(), self.monitor().scale);
        let item = Item::new(number(BUTTON, index), Role::Button, name.get(), spot).with_key(key).with_value(value);
        // What becomes of the first one is said in words.
        let item = item.enabled(look.is_usable(button));
        if button == Button::Play { item.quiet() } else { item }
    }

    /// What somebody wants to have pressed with an aid. Otherwise the keyboard goes there.
    pub fn answer(&mut self, easel: &Easel, state: &State, (number, deed): (u32, Deed)) -> Result<Option<Button>> {
        let (kind, index) = kind_of(number);
        let button = BUTTONS.get(index).copied().filter(|_| kind == BUTTON);
        let is_usable = |button: &Button| self.look.as_ref().is_some_and(|look| look.is_usable(*button));
        let Some(button) = button.filter(is_usable) else { return Ok(None) };
        if deed == Deed::Focus {
            self.take_keyboard();
            self.focus(easel, state, Some(button))?;
        }
        Ok(Some(button).filter(|_| deed == Deed::Press))
    }

    /// It is on the screen now, so it says what to do first.
    pub(super) fn introduce(&mut self) {
        self.said = self.look.as_ref().map(|look| look.words);
        self.touch.announce(self.said.unwrap_or_default(), false);
    }

    /// As long as everything goes on as before there is nothing to say.
    pub(super) fn tell_news(&mut self, state: &State) {
        let (Some(look), Some(said)) = (&self.look, self.said) else { return };
        let words = if state.has_news() { look.words } else { "" };
        if words != said {
            self.touch.announce(words, false);
        }
        self.said = Some(words);
    }
}

/// Keys that turn a page. They are meant for the page, and not for the panel next to it.
pub fn turns_page(key: VIRTUAL_KEY) -> bool {
    matches!(key, VK_PRIOR | VK_NEXT | VK_HOME | VK_END | VK_UP | VK_DOWN | VK_LEFT | VK_RIGHT)
}

/// Sends such a key on to whoever has the keyboard now. The user lets it go over there.
pub fn pass_on(key: VIRTUAL_KEY) {
    let input = KEYBDINPUT { wVk: key, dwFlags: KEYEVENTF_EXTENDEDKEY, ..Default::default() };
    let input = INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: input } };
    // SAFETY: The structure is complete.
    unsafe { SendInput(&[input], size_of::<INPUT>() as i32) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tab_goes_around() {
        let all = |_| true;
        assert_eq!(next(None, true, all), Some(Button::Play));
        assert_eq!(next(Some(Button::Play), true, all), Some(Button::Direction));
        assert_eq!(next(Some(Button::Cancel), true, all), Some(Button::Play));
        assert_eq!(next(None, false, all), Some(Button::Cancel));
        // Nothing else can be done any more while the image is being finished.
        let last = |button| button == Button::Cancel;
        assert_eq!(next(Some(Button::Done), true, last), Some(Button::Cancel));
        assert_eq!(next(Some(Button::Cancel), false, last), Some(Button::Cancel));
    }

    #[test]
    fn letters_are_not_for_the_page() {
        assert!(turns_page(VK_NEXT) && turns_page(VK_UP));
        assert!(!turns_page(VIRTUAL_KEY(0x20)) && !turns_page(VIRTUAL_KEY(0x41)));
    }
}
