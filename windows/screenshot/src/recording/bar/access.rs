//! What is on the bar for those who cannot see it.

use screenshot_access::{Deed as Asked, Item as Told, Role, Scene};
use windows::core::Result;

use super::face::{hint, is_switch};
use super::hands::Deed;
use super::items::{Button, Item, Knob};
use super::layout::ARROW;
use super::window::Bar;
use crate::access::{kind_of, number, place_of};
use crate::canvas::Easel;
use crate::recording::drawing::{COLORS, TOOLS};
use crate::texts;

const BUTTON: u8 = 1;
/// What the arrow next to a button opens.
const MENU: u8 = 2;
const CLOCK: u8 = 3;
const FINISHING: u8 = 4;

/// The same for as long as there is such a button, wherever it is on the bar.
fn index_of(button: Button) -> usize {
    const ALL: [Button; 18] = [
        Button::SystemSound,
        Button::Microphone,
        Button::Camera,
        Button::Pointer,
        Button::Clicks,
        Button::Keys,
        Button::Draw,
        Button::Format,
        Button::Close,
        Button::Start,
        Button::Wait,
        Button::Pause,
        Button::More,
        Button::Stop,
        Button::TakeBack,
        Button::Clear,
        Button::Fading,
        Button::EndDrawing,
    ];
    let place = |found: Option<usize>| found.unwrap_or(99);
    match button {
        Button::Tool(tool) => 100 + place(TOOLS.iter().position(|known| *known == tool)),
        Button::Color(color) => 200 + place(COLORS.iter().position(|(_, known)| *known == color)),
        _ => place(ALL.iter().position(|known| *known == button)),
    }
}

fn role(button: Button) -> Role {
    match button {
        Button::Tool(_) | Button::Color(_) => Role::Choice,
        Button::Draw | Button::Fading => Role::Switch,
        _ if is_switch(button) => Role::Switch,
        _ if button.is_menu() => Role::Menu,
        _ => Role::Button,
    }
}

impl Bar {
    /// Tells whoever listens what is on it.
    pub fn describe(&self) {
        self.touch.tell(|| {
            let things = self.layout.groups.iter().flat_map(|group| &group.items);
            let items = things.flat_map(|(item, place)| self.told(item, *place)).collect();
            Scene::new(items, self.focus_for_readers())
        });
    }

    /// Without a button of its own the keyboard is on the large one, because Return presses that.
    fn focus_for_readers(&self) -> Option<u32> {
        let large = || self.layout.knobs().map(|(knob, _)| knob.button).find(|button| button.is_large());
        let button = self.hands.focused.or_else(large).filter(|_| self.touch.has_keyboard())?;
        Some(number(BUTTON, index_of(button)))
    }

    fn told(&self, item: &Item, place: [f32; 4]) -> Vec<Told> {
        let at = |place: [f32; 4]| place_of(place, self.place.origin(), self.stand.scale);
        match item {
            Item::Knob(knob) => {
                self.told_knob(knob, at(place), at([place[0] + place[2] - ARROW, place[1], ARROW, place[3]]))
            }
            // It goes on all the time, and nobody wants to hear every second of it.
            Item::Clock { time, size, .. } => {
                let clock = Told::new(number(CLOCK, 0), Role::Text, texts::RECORD_TIME.get(), at(place));
                vec![clock.with_value(format!("{time}, {size}")).quiet()]
            }
            Item::Finishing => {
                vec![Told::new(number(FINISHING, 0), Role::Text, texts::RECORD_FINISHING.get(), at(place))]
            }
            Item::Divider | Item::Wave => Vec::new(),
        }
    }

    fn told_knob(&self, knob: &Knob, place: screenshot_access::Place, arrow: screenshot_access::Place) -> Vec<Told> {
        let ((name, key), index) = (hint(knob.button, knob.is_on, &self.hot_key), index_of(knob.button));
        let button = Told::new(number(BUTTON, index), role(knob.button), name, place).with_key(key);
        let button = button.with_value(knob.word.unwrap_or_default()).on(knob.is_on).enabled(knob.is_usable);
        let menu = || Told::new(number(MENU, index), Role::Menu, name, arrow).enabled(knob.is_usable);
        [button].into_iter().chain(knob.has_arrow.then(menu)).collect()
    }

    /// Has something read aloud that people can only see.
    pub fn announce(&self, words: &str) {
        self.touch.announce(words, false);
    }

    /// Does to a part of it what a click does, or puts the keyboard there.
    pub(super) fn answer(&mut self, easel: &Easel, (number, deed): (u32, Asked)) -> Result<Option<Deed>> {
        let (kind, index) = kind_of(number);
        let knob = self.layout.knobs().map(|(knob, _)| knob).find(|knob| index_of(knob.button) == index);
        let Some(Knob { button, .. }) = knob.filter(|knob| knob.is_usable && matches!(kind, BUTTON | MENU)) else {
            return Ok(None);
        };
        match deed {
            Asked::Press if kind == MENU || button.is_menu() => Ok(Some(Deed::Open(button))),
            Asked::Press => Ok(Some(Deed::Press(button))),
            Asked::Focus => {
                self.take_keyboard();
                self.focus(easel, Some(button)).map(|()| None)
            }
            Asked::Look => Ok(None),
        }
    }
}

#[cfg(test)]
mod tests {
    use screenshot_settings::Settings;

    use super::*;
    use crate::recording::bar::{Palette, offer, tools};

    #[test]
    fn every_button_has_a_number_of_its_own() {
        let palette = Palette { tool: None, color: 0, can_take_back: true, has_marks: true, is_fading: false };
        let groups = [offer(&Settings::default(), false, false), tools(palette)].concat();
        let knob = |item: &Item| if let Item::Knob(knob) = item { Some(index_of(knob.button)) } else { None };
        let mut all: Vec<usize> = groups.iter().flatten().filter_map(knob).collect();
        let count = all.len();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), count);
        assert!(all.iter().all(|index| index % 100 != 99), "everybody knows all of them");
    }
}
