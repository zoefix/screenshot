//! What is on the card around the text, for those who cannot see it or use no mouse. The text speaks for itself.

use screenshot_access::{Deed, Item, Role, Scene};
use windows::core::Result;

use super::{Action, Card};
use crate::access::{number, place_of};
use crate::canvas::Easel;
use crate::keyboard;
use crate::reading::layout::{Button, Form, INNER, SIDE, TITLE};
use crate::texts;

const HEADING: u8 = 1;
/// An address or what is in a code.
const ROW: u8 = 2;
/// As much of the text as anybody wants to hear who has not asked for it.
const MOST_LETTERS: usize = 300;

fn number_of(button: Button) -> u32 {
    match button {
        Button::Close => number(3, 0),
        Button::Form(form) => number(4, form as usize),
        Button::Copy => number(5, 0),
        Button::Open(row) => number(6, row),
        Button::CopyRow(row) => number(7, row),
    }
}

impl Card {
    /// Tells whoever listens what is around the text.
    pub fn describe(&self) {
        self.frame.tell(|| {
            let at = |place: [f32; 4]| place_of(place, self.place.origin(), self.scale);
            let heading = at([SIDE, 0.0, INNER, 2.0 * TITLE]);
            let mut items = vec![Item::new(number(HEADING, 0), Role::Text, texts::READ_COPIED.get(), heading)];
            let rows = self.rows.iter().zip(&self.layout.rows).enumerate();
            items.extend(
                rows.map(|(index, (row, place))| {
                    Item::new(number(ROW, index), Role::Text, row.text.as_str(), at(*place))
                }),
            );
            items.extend(self.layout.buttons().map(|(button, place)| self.item(button, at(place))));
            let focus = self.focused.filter(|_| self.frame.has_keyboard());
            Scene::new(items, focus.map(number_of))
        });
    }

    fn item(&self, button: Button, place: screenshot_access::Place) -> Item {
        let about = |row: usize| self.rows.get(row).map_or("", |row| row.text.as_str());
        let item = |role: Role, name: texts::Text| Item::new(number_of(button), role, name.get(), place);
        match button {
            Button::Close => item(Role::Button, texts::CLOSE).with_key("Esc"),
            Button::Form(form) => {
                let name = if form == Form::Paragraphs { texts::READ_FORM_TEXT } else { texts::READ_FORM_LAYOUT };
                item(Role::Choice, name).on(form == self.form).with_help(texts::READ_FORM_HELP.get())
            }
            Button::Copy => item(Role::Button, texts::COPY).with_key("Ctrl+C"),
            Button::Open(row) => item(Role::Button, texts::READ_OPEN).with_help(about(row)),
            Button::CopyRow(row) => item(Role::Button, texts::COPY).with_help(about(row)),
        }
    }

    /// Does to a button what a click does, or puts the keyboard there.
    pub(super) fn answer(&mut self, easel: &Easel, (number, deed): (u32, Deed)) -> Result<Option<Action>> {
        let button = self.layout.buttons().map(|(button, _)| button).find(|button| number_of(*button) == number);
        let Some(button) = button.filter(|_| deed != Deed::Look) else { return Ok(None) };
        self.stay.keep();
        if deed == Deed::Press {
            return self.press(easel, button);
        }
        keyboard::borrow(self.frame.window);
        self.frame.focus();
        self.focus(easel, Some(button)).map(|()| None)
    }

    /// Somebody has gone to it with the keys, and will close it when they are done.
    pub fn take_keyboard(&mut self, easel: &Easel) -> Result<()> {
        self.stay.keep();
        keyboard::borrow(self.frame.window);
        if let Some(text) = &self.text {
            text.focus();
            return Ok(());
        }
        self.frame.focus();
        self.focus(easel, self.layout.next(None, true))
    }

    /// What was read, for those who do not see the card come.
    pub fn announce(&self) {
        let text: String = self.texts[self.form as usize].chars().take(MOST_LETTERS).collect();
        self.frame.announce(&format!("{}: {text}", texts::READ_COPIED.get()));
    }
}
