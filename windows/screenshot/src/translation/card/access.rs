//! What is on the card of a block for those who cannot see it. The texts are controls of the system, which speak for
//! themselves.

use screenshot_access::{Deed as Asked, Item, Role, Scene};
use windows::core::Result;

use super::hands::Deed;
use super::layout::{Button, INNER};
use super::window::BlockCard;
use crate::access::{number, place_of};
use crate::canvas::Easel;
use crate::keyboard;
use crate::texts;

const BUTTON: u8 = 1;
const NOTE: u8 = 2;

fn number_of(button: Button) -> u32 {
    number(BUTTON, button as usize)
}

impl BlockCard {
    /// Tells whoever listens what is around the texts.
    pub fn describe(&self) {
        self.frame.tell(|| {
            let at = |place: [f32; 4]| place_of(place, self.place.origin(), self.scale);
            let note = self.note.as_deref().zip(self.layout.row.as_ref()).map(|(note, row)| {
                Item::new(number(NOTE, 0), Role::Text, note, at([row.note.0, row.note.1, INNER, 16.0]))
            });
            let buttons = self.layout.buttons().map(|(button, place)| self.item(button, at(place)));
            let focus = self.focused.filter(|_| self.frame.has_keyboard()).map(number_of);
            Scene::new(buttons.chain(note).collect(), focus)
        });
    }

    fn item(&self, button: Button, place: screenshot_access::Place) -> Item {
        let (name, role, is_on) = match button {
            Button::CopyOriginal => (texts::TRANSLATE_CARD_COPY_ORIGINAL, Role::Button, false),
            Button::CopyTranslation => (texts::TRANSLATE_CARD_COPY_TRANSLATION, Role::Button, false),
            Button::Restore => (texts::TRANSLATE_CARD_ORIGINAL, Role::Switch, self.contents.is_restored),
            Button::Glossary => (texts::TRANSLATION_GLOSSARY, Role::Switch, self.note.is_some()),
            Button::Write => (texts::TRANSLATE_CARD_WRITE, Role::Button, false),
            Button::Add => (texts::TRANSLATION_GLOSSARY_ADD, Role::Button, false),
        };
        let key = if button == Button::Write { "Enter" } else { "" };
        Item::new(number_of(button), role, name.get(), place).with_key(key).on(is_on).enabled(self.can_use(button))
    }

    /// Does to a button what a click does, or puts the keyboard there.
    pub(super) fn answer(&mut self, easel: &Easel, (number, deed): (u32, Asked)) -> Result<Option<Deed>> {
        let button = self.layout.buttons().map(|(button, _)| button).find(|button| number_of(*button) == number);
        match (deed, button) {
            (Asked::Press, Some(button)) => self.press(easel, button),
            (Asked::Focus, Some(button)) => {
                keyboard::borrow(self.frame.window);
                self.frame.focus();
                self.focus(easel, Some(button)).map(|()| None)
            }
            _ => Ok(None),
        }
    }
}
