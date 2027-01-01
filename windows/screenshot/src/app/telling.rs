//! Tells screen readers and other aids what is in all windows, and does what somebody asks for with them. Nothing of
//! this happens as long as nobody listens.

use std::thread;

use screenshot_access::{Deed, is_wanted};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::SetTimer;
use windows::core::Result;

use super::visit::{Rest, Visit};
use super::{App, Sendable, WORDS, WORDS_TIMER};
use crate::candidates::Kind;
use crate::geometry::Area;
use crate::keyboard::is_at;
use crate::notice::Notice;
use crate::overlay::{About, Part, Seen, Stop, distance, size};
use crate::resident::is_listening;
use crate::source;
use crate::texts;

/// What the arrow keys work on right now.
struct Found {
    name: String,
    value: String,
    place: Area,
}

impl App {
    /// Something has happened, so there may be something to tell.
    pub(super) fn describe(&mut self) {
        if !is_wanted() {
            return;
        }
        self.describe_selection();
        self.thumbnails.describe();
        self.pins.describe();
        self.desk.describe();
        self.translation.describe();
        if let Some(roll) = &self.roll {
            roll.describe();
        }
        if let Some(filming) = &self.filming {
            filming.film.describe();
        }
        let countdown = self.countdown.as_ref().map(|countdown| &countdown.notice);
        self.notice.iter().chain(countdown).for_each(Notice::describe);
    }

    /// Has something read aloud that there is no window for.
    pub(super) fn say_aloud(&self, words: &str) {
        self.voice.announce(words, false);
    }

    /// While the pointer or something else is on its way, nobody wants to hear about every step.
    pub(super) fn wait_for_rest(&self) {
        // SAFETY: A timer of this window, which begins anew each time.
        unsafe { SetTimer(Some(self.window), WORDS_TIMER, WORDS, None) };
    }

    // MARK: The selection

    /// Has something read aloud, after everything that has changed is known.
    pub(super) fn announce(&mut self, words: &str, is_urgent: bool) {
        if let Some(visit) = self.visit.as_mut().filter(|_| is_wanted() && !words.is_empty()) {
            visit.words = Some((words.to_owned(), is_urgent));
        }
    }

    /// Says something next to the selection as well.
    pub(super) fn remark(&mut self, index: usize, words: &str, key: &str) -> Result<()> {
        self.announce(words, false);
        self.slots[index].curtain.say(&self.easel, Some((words, key)))
    }

    /// The keys change something, and what has become of it is told once they rest.
    pub(super) fn tell_later(&mut self, rest: Rest) {
        if let Some(visit) = self.visit.as_mut().filter(|_| is_wanted()) {
            visit.rest = Some(rest);
            self.wait_for_rest();
        }
    }

    pub(super) fn tell_rest(&mut self) {
        let Some(visit) = &mut self.visit else { return };
        let (rest, index) = (visit.rest.take(), visit.active);
        let area = self.slots[index].selection.area();
        let words = match (rest, area) {
            (Some(Rest::Pointer), _) => self.words_at_pointer(),
            (Some(Rest::Size), Some(area)) => selected(area),
            (Some(Rest::Place), Some(area)) => distance(area.left, area.top),
            (Some(Rest::Mark), Some(area)) => self.place_of_mark(index, area).unwrap_or_default(),
            _ => return,
        };
        self.announce(&words, false);
    }

    /// What is under the pointer, or how large the area is by now.
    pub(super) fn words_at_pointer(&self) -> String {
        let Some(visit) = &self.visit else { return String::new() };
        let Found { name, value, .. } = self.found(visit, visit.active);
        let is_proposing = self.slots[visit.active].selection.area().is_none() && !visit.is_measuring;
        if is_proposing { format!("{name}, {value}") } else { value }
    }

    fn place_of_mark(&self, index: usize, area: Area) -> Option<String> {
        let mark = self.visit.as_ref()?.drawing.as_ref()?.controller.document.selection()?;
        let scale = f64::from(self.slots[index].curtain.monitor.scale);
        let pixels = |points: f64| (points * scale).round() as i32;
        let (width, height) = (pixels(mark.area.width), pixels(mark.area.height));
        let place = distance(pixels(mark.area.x) - area.left, pixels(mark.area.y) - area.top);
        Some(format!("{}, {place}", size(Area { left: 0, top: 0, right: width, bottom: height })))
    }

    fn found(&self, visit: &Visit, index: usize) -> Found {
        let (slot, is_active) = (&self.slots[index], index == visit.active);
        let readout = slot.curtain.readout.clone().unwrap_or_default();
        let (area, bounds) = (slot.selection.area(), slot.curtain.monitor.bounds());
        let candidate = visit.found.get(visit.level).filter(|_| is_active);
        let text = |text: texts::Text| text.get().to_owned();
        match (area, candidate) {
            (None, found) if visit.is_measuring && is_active => {
                let place = found.map_or(bounds, |found| found.area);
                Found { name: text(texts::KEYS_RULER), value: readout, place }
            }
            (Some(place), _) if visit.is_picking => {
                Found { name: text(texts::MARKS_PICK_COLOR), value: readout, place }
            }
            (Some(place), _) => {
                let size = size(place);
                let value = if slot.selection.is_chosen() {
                    format!("{size}, {}", distance(place.left, place.top))
                } else {
                    size
                };
                Found { name: text(texts::HISTORY_KIND_SELECTION), value, place }
            }
            (None, Some(found)) => {
                let name = match found.kind {
                    Kind::Element => text(texts::ACCESS_ELEMENT),
                    Kind::Window(window) => self.name_of(visit, index, window),
                    Kind::Monitor => text(texts::HISTORY_KIND_DISPLAY),
                };
                Found { name, value: size(found.area), place: found.area }
            }
            (None, None) => Found { name: text(texts::HISTORY_KIND_DISPLAY), value: size(bounds), place: bounds },
        }
    }

    /// Of the program that a window belongs to.
    fn name_of(&self, visit: &Visit, index: usize, window: usize) -> String {
        let seen = visit.seen.get(index).and_then(|all| all.iter().find(|seen| seen.index == window));
        seen.map_or_else(|| texts::HISTORY_KIND_WINDOW.get().to_owned(), |seen| seen.name.clone())
    }

    /// Finds out once for each selection what the windows are called. That takes a moment, because every program has to
    /// be asked, and somebody who only listens to the keyboard for a program of their own must not notice any of it.
    fn look_at_windows(&mut self) {
        let is_new = |visit: &&mut Visit| !visit.knows_windows && !visit.windows.is_empty();
        let Some(visit) = self.visit.as_mut().filter(is_new) else { return };
        visit.knows_windows = true;
        let (id, windows) = (visit.id, Sendable(visit.windows.iter().map(|window| window.handle).collect::<Vec<_>>()));
        let names = move || -> Vec<String> {
            let name = |window: HWND| source::of(window).app;
            let usual = || texts::HISTORY_KIND_WINDOW.get().to_owned();
            windows.get().into_iter().map(|window| name(window).unwrap_or_else(usual)).collect()
        };
        if is_listening() {
            return self.take_names(id, &names());
        }
        let mail = self.mail.0.clone();
        thread::spawn(move || {
            let names = names();
            mail.run(move |app| {
                app.take_names(id, &names);
                Ok(())
            });
        });
    }

    /// The windows that can be seen on each monitor.
    fn take_names(&mut self, id: u32, names: &[String]) {
        let Some(visit) = self.visit.as_mut().filter(|visit| visit.id == id) else { return };
        let windows = &visit.windows;
        let on = |monitor: Area| -> Vec<Seen> {
            let seen = |index: usize| {
                let place = windows[index].place.shared_with(monitor)?.moved(-monitor.left, -monitor.top);
                Some(Seen { index, name: names.get(index)?.clone(), place })
            };
            source::seen_in(monitor, windows).into_iter().filter_map(seen).collect()
        };
        visit.seen = self.slots.iter().map(|slot| on(slot.curtain.monitor.place)).collect();
    }

    fn describe_selection(&mut self) {
        self.look_at_windows();
        self.follow_pointer();
        let Some(visit) = &self.visit else { return };
        for (index, slot) in self.slots.iter().enumerate().filter(|(_, slot)| slot.curtain.is_shown()) {
            slot.curtain.tell(&self.about(visit, index));
        }
        let Some(visit) = &mut self.visit else { return };
        if let Some((words, is_urgent)) = visit.words.take() {
            self.slots[visit.active].curtain.announce(&words, is_urgent);
        }
    }

    fn about<'a>(&'a self, visit: &'a Visit, index: usize) -> About<'a> {
        let slot = &self.slots[index];
        let Found { name, value, place } = self.found(visit, index);
        let drawing = visit.drawing.as_ref().filter(|drawing| drawing.index == index);
        let typing = drawing.and_then(|drawing| drawing.typing.as_ref());
        let typed = match (typing, &visit.typed) {
            (Some(typing), _) => Some((texts::MARKS_TOOL_TEXT.get(), typing.shown())),
            (None, Some(typed)) => Some((texts::SELECTION_SIZE.get(), typed.clone())),
            (None, None) => None,
        };
        About {
            name,
            value,
            place,
            is_chosen: slot.selection.is_chosen(),
            windows: visit.seen.get(index).cloned().unwrap_or_default(),
            controller: drawing.map(|drawing| &drawing.controller),
            style: self.style_name(visit),
            typed: typed.filter(|_| index == visit.active),
            sheet: visit.sheet.filter(|_| index == visit.active),
            has_keyboard: index == visit.active && is_at(slot.curtain.window),
        }
    }

    /// Who moves the pointer to another monitor with the keys goes there, too. For everybody else it does not matter
    /// which of the curtains has the keyboard.
    fn follow_pointer(&self) {
        let Some(visit) = self.visit.as_ref().filter(|visit| !visit.is_dragging) else { return };
        let active = &self.slots[visit.active].curtain;
        let is_on_another = self.slots.iter().any(|slot| is_at(slot.curtain.window)) && !is_at(active.window);
        if is_on_another && active.is_shown() {
            active.take_keyboard();
        }
    }

    // MARK: What somebody asks for

    /// Does to a part of a curtain what a click does, or puts the keyboard there.
    pub(super) fn act_on_part(&mut self, index: usize, number: u32, deed: Deed) -> Result<()> {
        let Some(part) = Part::read(number).filter(|_| deed != Deed::Look) else { return Ok(()) };
        let is_press = deed == Deed::Press;
        if !self.slots[index].selection.is_chosen() {
            return match part {
                Part::Window(window) if is_press => self.take_window(index, window),
                Part::Screen if is_press => {
                    let whole = self.slots[index].curtain.monitor.bounds();
                    self.take_area(index, whole)
                }
                _ => Ok(()),
            };
        }
        match part {
            Part::Mark(id) => self.choose_mark(index, id, is_press),
            Part::Button(button) if is_press => self.push(button),
            Part::Choice(choice) if is_press => {
                let pick = self.slots[index].curtain.pick(choice);
                pick.map_or(Ok(()), |pick| self.pick(pick))
            }
            Part::Size if is_press => self.type_size(),
            Part::Button(button) => self.put_keyboard_on(index, Some(Stop::Button(button))),
            Part::Choice(choice) => self.put_keyboard_on(index, Some(Stop::Choice(choice))),
            Part::Area => self.choose_no_mark(index),
            _ => Ok(()),
        }
    }

    fn take_window(&mut self, index: usize, window: usize) -> Result<()> {
        let Some(visit) = &mut self.visit else { return Ok(()) };
        let monitor = &self.slots[index].curtain.monitor;
        let Some(window) = visit.windows.get(window).copied() else { return Ok(()) };
        let Some(area) = window.place.shared_with(monitor.place) else { return Ok(()) };
        let area = area.moved(-monitor.place.left, -monitor.place.top);
        visit.taken = Some(window.handle);
        self.take_area(index, area)
    }

    fn take_area(&mut self, index: usize, area: Area) -> Result<()> {
        let is_free = self.slots.iter().all(|slot| slot.selection.area().is_none());
        let Some(visit) = self.visit.as_mut().filter(|_| is_free) else { return Ok(()) };
        (visit.active, visit.is_measuring) = (index, false);
        self.slots[index].selection.select(area);
        self.show_sheet(None)?;
        self.go_on(index, None)
    }
}

/// What has been selected, in words.
pub(super) fn selected(area: Area) -> String {
    texts::SELECTION_ANNOUNCE.with_all(&[&area.width().to_string(), &area.height().to_string()])
}
