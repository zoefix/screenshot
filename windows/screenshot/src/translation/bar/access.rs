//! What is on the bar for those who cannot see it. Everything on it has a key that works on the picture, or is in the
//! menu, so the keyboard never comes here.

use screenshot_access::{Deed, Item, Role, Scene};

use super::face::hints;
use super::layout::{Button, Part, Place};
use super::window::Bar;
use crate::access::{number, place_of};
use crate::translation::command::Mode;

const BUTTON: u8 = 1;
const STATUS: u8 = 2;

fn number_of(button: Button) -> u32 {
    let index = match button {
        Button::Languages => 0,
        Button::CopyText => 1,
        Button::Save => 2,
        Button::Pin => 3,
        Button::Edit => 4,
        Button::Settings => 5,
        Button::Close => 6,
        Button::CopyPicture => 7,
        Button::Mode(mode) => 10 + Mode::ALL.iter().position(|known| *known == mode).unwrap_or(0),
        Button::Action(action) => 20 + action as usize,
    };
    number(BUTTON, index)
}

impl Bar {
    /// Tells whoever listens what is on it.
    pub fn describe(&self) {
        self.touch.tell(|| {
            let parts = self.layout.pieces.iter().flat_map(|piece| &piece.parts);
            Scene::new(parts.filter_map(|(part, place)| self.told(*part, *place)).collect(), None)
        });
    }

    fn told(&self, part: Part, place: Place) -> Option<Item> {
        let place = place_of(place, self.place().origin(), self.stand.scale);
        let button = match part {
            Part::Divider => return None,
            Part::Status => {
                let status = self.state.status;
                let item = Item::new(number(STATUS, 0), Role::Text, status.text(), place);
                // Whoever waits hears from the picture how it is going.
                return Some(item.with_help(status.detail().unwrap_or_default()).quiet());
            }
            Part::Button(button) => button,
        };
        let (name, key) = match button {
            Button::Action(action) => (action.name(), ""),
            _ => hints(button).first().copied().unwrap_or_default(),
        };
        let role = match button {
            Button::Mode(_) => Role::Choice,
            Button::Languages => Role::Menu,
            _ => Role::Button,
        };
        let languages = || {
            let names = [self.state.source.as_deref(), Some(self.state.target.as_str())];
            names.into_iter().flatten().collect::<Vec<_>>().join(", ")
        };
        let value = if button == Button::Languages { languages() } else { String::new() };
        let item = Item::new(number_of(button), role, name, place).with_key(key).with_value(value);
        Some(item.on(button == Button::Mode(self.state.mode)).enabled(self.state.can_use(button)))
    }

    /// The button that somebody has pressed with an aid.
    pub(super) fn pressed(&self, (number, deed): (u32, Deed)) -> Option<Button> {
        let parts = self.layout.pieces.iter().flat_map(|piece| &piece.parts);
        let mut buttons =
            parts.filter_map(|(part, _)| if let Part::Button(button) = part { Some(*button) } else { None });
        let button = buttons.find(|button| number_of(*button) == number)?;
        (deed == Deed::Press && self.state.can_use(button)).then_some(button)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::translation::status::Action;

    #[test]
    fn every_button_has_a_number_of_its_own() {
        let buttons = [Button::Languages, Button::CopyText, Button::Save, Button::Pin, Button::Edit, Button::Settings];
        let others = [Button::Close, Button::CopyPicture].into_iter().chain(Mode::ALL.map(Button::Mode));
        let actions = [Action::Settings, Action::Stay, Action::Cover, Action::Retry].map(Button::Action);
        let mut all: Vec<u32> = buttons.into_iter().chain(others).chain(actions).map(number_of).collect();
        let count = all.len();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), count);
    }
}
