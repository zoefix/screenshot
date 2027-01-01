//! Pinned images without a mouse, and for those who cannot see them.

use screenshot_access::{Deed as Asked, Item, Role, Scene, is_wanted};
use windows::Win32::Foundation::HWND;
use windows::core::Result;

use super::board::{Board, PAUSE, WORDS_TIMER, set_timer};
use super::menu::{self, About, Entry};
use super::window::Pin;
use crate::access::{kind_of, number, place};
use crate::canvas::Easel;
use crate::geometry::{Area, Point};
use crate::texts;

const IMAGE: u8 = 1;
/// Of the menu.
const ENTRY: u8 = 2;
/// Of the text in the image, as long as somebody reads it.
const PARAGRAPH: u8 = 3;

fn percent(share: f64) -> String {
    ((share * 100.0).round() as i64).to_string()
}

impl Pin {
    pub fn about(&self) -> About {
        About { lets_through: self.lets_through, is_read: self.words.is_some(), opacity: self.opacity() }
    }

    /// How large it is and how much shines through it, in words.
    fn look(&self) -> String {
        let (size, opacity) = (percent(self.pose.zoom()), percent(self.opacity().into()));
        // Two of these signs stand for one in the text.
        texts::ACCESS_PIN_LOOK.with_all(&[&size, &opacity]).replace("%%", "%")
    }

    /// Has something read aloud that people can only see.
    pub fn announce(&self, words: &str) {
        self.face.announce(words, false);
    }

    /// Where the menu opens that somebody has asked for with a key.
    pub fn corner(&self) -> Point {
        let place = self.goal();
        Point::new(place.left, place.bottom)
    }

    fn describe(&self) {
        self.face.tell(|| {
            let (goal, about) = (self.goal(), self.about());
            let whole = place(goal, Point::default());
            let image = Item::new(number(IMAGE, 0), Role::Image, texts::PIN_NAME.get(), whole);
            let mut items = vec![image.with_value(self.look()).with_help(texts::ACCESS_PIN_HELP.get()).quiet()];
            items.extend(menu::entries().enumerate().map(|(index, (entry, text, key))| {
                let role = match entry {
                    Entry::LetThrough | Entry::Read => Role::Switch,
                    Entry::Opacities => Role::Menu,
                    _ => Role::Button,
                };
                Item::new(number(ENTRY, index), role, text.get(), whole).with_key(key).on(about.is_on(entry))
            }));
            items.extend(self.paragraphs(goal));
            Scene::new(items, self.face.has_keyboard().then(|| number(IMAGE, 0)))
        });
    }

    /// The text in the image, each paragraph where it is.
    fn paragraphs(&self, goal: Area) -> Vec<Item> {
        let Some(session) = self.words.as_ref().and_then(|words| words.session()) else { return Vec::new() };
        let text = session.text();
        let (width, height) = text.size();
        let (across, down) = (goal.width() as f32 / width.max(1) as f32, goal.height() as f32 / height.max(1) as f32);
        let item = |(index, range): (usize, &std::ops::Range<usize>)| {
            let areas = text.areas(range);
            let side = |ends: &dyn Fn(&screenshot_reading::Area) -> f32, best: fn(f32, f32) -> f32| {
                areas.iter().map(ends).reduce(best).unwrap_or_default()
            };
            let spot = Area {
                left: (side(&|area| area.x, f32::min) * across) as i32,
                top: (side(&|area| area.y, f32::min) * down) as i32,
                right: (side(&|area| area.right(), f32::max) * across) as i32,
                bottom: (side(&|area| area.bottom(), f32::max) * down) as i32,
            };
            Item::new(number(PARAGRAPH, index), Role::Text, text.part(range), place(spot, goal.origin()))
        };
        text.paragraphs().iter().enumerate().map(item).collect()
    }
}

impl Board {
    /// The one in front first, without those that nobody can see.
    pub fn windows(&self) -> impl Iterator<Item = HWND> {
        self.pins.iter().rev().filter(|pin| !pin.is_hidden).map(Pin::window)
    }

    /// Whether Tab goes through the text in an image, instead of leaving it.
    pub fn has_text(&self, window: HWND) -> bool {
        self.pin(window).and_then(|pin| pin.words.as_ref()).is_some_and(|words| words.session().is_some())
    }

    /// Somebody has gone to it with the keys.
    pub fn take_keyboard(&mut self, easel: &Easel, window: HWND) -> Result<()> {
        let Some(index) = self.index(window) else { return Ok(()) };
        let pin = &mut self.pins[index];
        pin.raise();
        pin.take_keyboard();
        pin.focus(easel, true)
    }

    /// Tells whoever listens what is in all of them.
    pub fn describe(&self) {
        self.pins.iter().for_each(Pin::describe);
    }

    /// The keys have changed how it looks, which is told once they rest.
    pub(super) fn tell_later(&self, index: usize) {
        if is_wanted() {
            set_timer(self.pins[index].window(), WORDS_TIMER, PAUSE);
        }
    }

    pub(super) fn tell_look(&self, index: usize) {
        let pin = &self.pins[index];
        pin.announce(&pin.look());
    }

    /// What is selected of the text in it is seen by everybody else.
    pub(super) fn tell_chosen(&self, index: usize) {
        let pin = &self.pins[index];
        if let Some(chosen) = pin.words.as_ref().and_then(|words| words.session()).and_then(|session| session.chosen())
        {
            pin.announce(chosen);
        }
    }

    /// What somebody wants to have done with an aid.
    pub(super) fn answer(
        &mut self,
        easel: &Easel,
        index: usize,
        (number, deed): (u32, Asked),
    ) -> Result<Option<Entry>> {
        match (deed, kind_of(number)) {
            (Asked::Focus, _) => self.take_keyboard(easel, self.pins[index].window()).map(|()| None),
            (Asked::Press, (ENTRY, entry)) => match menu::entries().nth(entry).map(|(entry, ..)| entry) {
                Some(Entry::Opacities) => Ok(self.ask(index, true)),
                entry => Ok(entry),
            },
            (Asked::Press, (IMAGE, _)) => Ok(self.ask(index, true)),
            _ => Ok(None),
        }
    }

    /// Lets somebody choose from the menu.
    pub(super) fn ask(&self, index: usize, is_by_key: bool) -> Option<Entry> {
        let pin = &self.pins[index];
        menu::ask(pin.window(), pin.about(), is_by_key.then(|| pin.corner()))
    }
}
