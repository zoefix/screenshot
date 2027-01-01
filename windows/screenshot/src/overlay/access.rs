//! What is on a curtain, for screen readers and other aids, and where the keyboard is on it.

use screenshot_access::{Item, Role, Scene};
use screenshot_marks::Controller;
use windows::core::Result;

use super::bar::{self, Button, tool_name};
use super::curtain::Curtain;
use super::hints::Sheet;
use crate::access::marks::{self, Mark};
use crate::access::{kind_of, number, place, place_of};
use crate::canvas::Easel;
use crate::geometry::Area;
use crate::texts;

/// Something on a curtain.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// What the arrow keys work on: the pointer at first, and then the area.
    Area,
    /// The whole monitor.
    Screen,
    /// A window on it, by its place in the list of the visit.
    Window(usize),
    /// By its number in the document.
    Mark(u64),
    /// By its place among the options of a tool.
    Choice(usize),
    Button(Button),
    Size,
    /// What somebody is typing.
    Typed,
    /// The words next to the bar.
    Said,
    /// Of the sheet with all keys.
    Row(usize),
}

/// Where the keyboard can be, besides the area and the annotations on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    Choice(usize),
    Button(Button),
}

/// A window that can be taken as a whole.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Seen {
    /// Its place in the list of the visit.
    pub index: usize,
    /// That of its program.
    pub name: String,
    /// The part of it that is on this monitor.
    pub place: Area,
}

/// What there is to know about a selection for those who cannot see it, besides what the curtain knows itself.
#[derive(Debug)]
pub struct About<'a> {
    /// What the arrow keys work on, and what can be said about it.
    pub name: String,
    pub value: String,
    pub place: Area,
    /// Something is selected already, and this is not about the pointer any more.
    pub is_chosen: bool,
    /// Those that can be seen, as long as nothing is selected.
    pub windows: Vec<Seen>,
    pub controller: Option<&'a Controller>,
    pub style: &'static str,
    /// What somebody is typing, and into what.
    pub typed: Option<(&'static str, String)>,
    pub sheet: Option<Sheet>,
    /// The keys come to this curtain.
    pub has_keyboard: bool,
}

/// How many pixels something has, in words.
pub fn size(area: Area) -> String {
    texts::ACCESS_SIZE.with_all(&[&area.width().to_string(), &area.height().to_string()])
}

/// How far something is from the corner of what it lies in, in words.
pub fn distance(left: i32, top: i32) -> String {
    texts::ACCESS_AREA_PLACE.with_all(&[&left.to_string(), &top.to_string()])
}

impl Part {
    fn number(self) -> u32 {
        let (kind, index) = match self {
            Self::Area => (1, 0),
            Self::Screen => (2, 0),
            Self::Window(index) => (3, index),
            Self::Mark(id) => (4, id as usize),
            Self::Choice(index) => (5, index),
            Self::Button(button) => (6, bar::buttons().position(|known| known == button).unwrap_or(0)),
            Self::Size => (7, 0),
            Self::Typed => (8, 0),
            Self::Said => (9, 0),
            Self::Row(index) => (10, index),
        };
        number(kind, index)
    }

    pub fn read(number: u32) -> Option<Self> {
        let (kind, index) = kind_of(number);
        Some(match kind {
            1 => Self::Area,
            2 => Self::Screen,
            3 => Self::Window(index),
            4 => Self::Mark(index as u64),
            5 => Self::Choice(index),
            6 => Self::Button(bar::buttons().nth(index)?),
            7 => Self::Size,
            8 => Self::Typed,
            9 => Self::Said,
            10 => Self::Row(index),
            _ => return None,
        })
    }

    fn item(self, role: Role, name: impl Into<String>, place: screenshot_access::Place) -> Item {
        Item::new(self.number(), role, name, place)
    }
}

/// What an annotation is called: its kind, and what it says.
pub fn name_of(mark: &Mark) -> String {
    let words = mark.words.iter().map(String::as_str);
    [tool_name(mark.tool).get()].into_iter().chain(words).collect::<Vec<_>>().join(" ")
}

impl Curtain {
    /// Tells whoever listens what is on it now.
    pub fn tell(&self, about: &About<'_>) {
        self.voice.tell(|| self.scene(about));
    }

    /// There is nothing on it any more, and the next time everything is new.
    pub fn fall_silent(&self) {
        self.voice.tell(Scene::default);
    }

    /// Has something read aloud that people can only see.
    pub fn announce(&self, words: &str, is_urgent: bool) {
        self.voice.announce(words, is_urgent);
    }

    fn scene(&self, about: &About<'_>) -> Scene {
        let origin = self.monitor.place.origin();
        let at = |area: Area| place(area, origin);
        let help = if about.is_chosen { texts::ACCESS_AREA_HELP } else { texts::ACCESS_SELECTION_HELP };
        let area = Part::Area.item(Role::Group, about.name.clone(), at(about.place));
        // What changes about it is told once the keys rest.
        let mut items = vec![area.with_value(about.value.clone()).with_help(help.get()).quiet()];
        if about.is_chosen {
            items.extend(about.controller.into_iter().flat_map(|controller| self.marks_of(controller, about.place)));
            items.extend(self.palette.told().into_iter().enumerate().map(|(index, told)| {
                let role = if told.is_choice { Role::Choice } else { Role::Button };
                Part::Choice(index).item(role, told.name, at(told.place)).on(told.is_chosen)
            }));
        } else {
            let window = |seen: &Seen| {
                let item = Part::Window(seen.index).item(Role::Button, seen.name.clone(), at(seen.place));
                item.with_value(size(seen.place))
            };
            items.extend(about.windows.iter().map(window));
            let whole = self.monitor.bounds();
            let screen = Part::Screen.item(Role::Button, texts::HISTORY_KIND_DISPLAY.get(), at(whole));
            // The key takes the one with the pointer.
            items.push(screen.with_value(size(whole)).with_key(if about.has_keyboard { "Enter" } else { "" }));
        }
        if self.bar.is_shown() {
            items.extend(bar::buttons().map(|button| self.button(button, about.style)));
        }
        if let Some(badge) = self.badge.place.filter(|_| about.is_chosen) {
            items.push(match &about.typed {
                Some((name, typed)) => {
                    Part::Typed.item(Role::Field, *name, at(badge)).with_value(typed.clone()).quiet()
                }
                None => {
                    let size = Part::Size.item(Role::Button, texts::SIZE.get(), at(badge)).with_key("D");
                    size.with_help(texts::SELECTION_SIZE_HELP.get())
                }
            });
        }
        if let Some((words, area)) = &self.said {
            items.push(Part::Said.item(Role::Text, words.clone(), at(*area)));
        }
        let rows = about.sheet.map(Sheet::told).unwrap_or_default();
        let middle = at(self.monitor.work);
        items.extend(rows.into_iter().enumerate().map(|(index, row)| Part::Row(index).item(Role::Text, row, middle)));
        let focus = about.has_keyboard.then(|| self.part_with_keyboard(about).number());
        Scene::new(items, focus)
    }

    fn part_with_keyboard(&self, about: &About<'_>) -> Part {
        let mark = about.controller.and_then(|controller| controller.document.selection());
        match (self.stop(), mark) {
            _ if about.typed.is_some() => Part::Typed,
            (Some(Stop::Choice(index)), _) => Part::Choice(index),
            (Some(Stop::Button(button)), _) => Part::Button(button),
            (None, Some(mark)) => Part::Mark(mark.id),
            (None, None) => Part::Area,
        }
    }

    /// The annotations on an area. Where they are in it is what matters about them.
    fn marks_of(&self, controller: &Controller, area: Area) -> Vec<Item> {
        let (scale, origin) = (self.monitor.scale, self.monitor.place.origin());
        let item = |mark: Mark| {
            let pixels = |points: f64| (points * f64::from(scale)).round() as i32;
            let value = distance(pixels(mark.area.x) - area.left, pixels(mark.area.y) - area.top);
            let place = place_of(mark.frame(), origin, scale);
            Part::Mark(mark.id).item(Role::Image, name_of(&mark), place).with_value(value).quiet()
        };
        marks::list(&controller.document).into_iter().map(item).collect()
    }

    fn button(&self, button: Button, style: &'static str) -> Item {
        let (tools, (name, key)) = (self.bar.tools, button.hint());
        let (role, is_on) = match button {
            Button::Tool(tool) => (Role::Choice, tools.chosen == Some(tool)),
            Button::Color => (Role::Switch, tools.is_picking),
            _ => (Role::Button, false),
        };
        let value = match button {
            Button::Style => style.to_owned(),
            Button::Color => tools.color.map_or_else(String::new, |color| format!("#{color:06X}")),
            _ => String::new(),
        };
        let place = place(self.bar.place_of(button), self.monitor.place.origin());
        let item = Part::Button(button).item(role, name.get(), place).with_key(key).with_value(value);
        item.on(is_on).enabled(button.is_usable(tools))
    }

    // MARK: Where the keyboard is

    /// The button or the option with the keyboard.
    pub fn stop(&self) -> Option<Stop> {
        self.palette.focused().map(Stop::Choice).or(self.bar.focused().map(Stop::Button))
    }

    pub fn put_keyboard_on(&mut self, easel: &Easel, stop: Option<Stop>) -> Result<()> {
        let (choice, button) = match stop {
            Some(Stop::Choice(index)) => (Some(index), None),
            Some(Stop::Button(button)) => (None, Some(button)),
            None => (None, None),
        };
        self.palette.focus(easel, choice)?;
        self.bar.focus(easel, button.filter(|_| self.bar.is_shown()))
    }

    /// Goes from the area to the options and then to the tools, or back. Returns false when nothing comes any more.
    pub fn walk(&mut self, easel: &Easel, is_forward: bool) -> Result<bool> {
        let goes_to_options = self.palette.is_shown()
            && match self.stop() {
                None => is_forward,
                Some(Stop::Choice(_)) => false,
                Some(Stop::Button(_)) => !is_forward,
            };
        let goes_to_tools = self.bar.is_shown()
            && !goes_to_options
            && match self.stop() {
                None => true,
                Some(Stop::Choice(_)) => is_forward,
                Some(Stop::Button(_)) => false,
            };
        if !goes_to_options && !goes_to_tools {
            return Ok(false);
        }
        self.put_keyboard_on(easel, None)?;
        if goes_to_options {
            self.palette.enter(easel)?
        } else {
            self.bar.enter(easel)?
        }
        Ok(true)
    }

    /// From one button or option to the next.
    pub fn step(&mut self, easel: &Easel, is_forward: bool) -> Result<()> {
        match self.stop() {
            Some(Stop::Choice(_)) => self.palette.step(easel, is_forward),
            Some(Stop::Button(_)) => self.bar.step(easel, is_forward),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use screenshot_model::{MarkArea, MarkTool};

    use super::*;

    #[test]
    fn every_part_has_a_number_of_its_own() {
        let parts = [Part::Area, Part::Screen, Part::Window(3), Part::Mark(3), Part::Choice(3), Part::Row(3)];
        let parts =
            parts.into_iter().chain([Part::Size, Part::Typed, Part::Said]).chain(bar::buttons().map(Part::Button));
        let parts: Vec<Part> = parts.collect();
        for (index, part) in parts.iter().enumerate() {
            assert_eq!(Part::read(part.number()), Some(*part));
            assert!(parts[..index].iter().all(|other| other.number() != part.number()), "{part:?}");
        }
        assert_eq!(Part::read(screenshot_access::WANTED), None);
    }

    #[test]
    fn annotations_are_called_what_they_are() {
        let area = MarkArea { x: 0.0, y: 0.0, width: 10.0, height: 10.0 };
        let mark = |tool, words: Option<&str>| Mark { id: 1, tool, words: words.map(str::to_owned), area };
        assert_eq!(name_of(&mark(MarkTool::Counter, Some("3"))), format!("{} 3", tool_name(MarkTool::Counter).get()));
        assert_eq!(name_of(&mark(MarkTool::Arrow, None)), tool_name(MarkTool::Arrow).get());
    }
}
