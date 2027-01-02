//! What the pointer and the keyboard do while something is selected.

use screenshot_image::ColorNotation;
use screenshot_marks::Cursor;
use screenshot_model::MarkDirection;
use screenshot_output::Shot;
use screenshot_settings::{ColorFormat, OutputStyle, key};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, VIRTUAL_KEY, VK_BACK, VK_CONTROL, VK_DOWN, VK_ESCAPE, VK_LEFT, VK_MENU,
    VK_RETURN, VK_RIGHT, VK_SHIFT, VK_SPACE, VK_TAB, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    IDC_ARROW, IDC_CROSS, IDC_IBEAM, IDC_SIZEALL, IDC_SIZENESW, IDC_SIZENS, IDC_SIZENWSE, IDC_SIZEWE, LoadCursorW, MSG,
    SetCursor, WM_CHAR, WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
    WM_RBUTTONUP, WM_SYSKEYDOWN, WM_SYSKEYUP,
};
use windows::core::{PCWSTR, Result};

use super::delivery::Wish;
use super::telling::selected;
use super::visit::{Purpose, Rest, Visit};
use super::{App, COMPOSED};
use crate::access::asked;
use crate::candidates::{self, Kind};
use crate::geometry::{Area, Point};
use crate::monitors;
use crate::output::copy_text;
use crate::overlay::{Button, Drawn, Sheet, Stop, Words, pixels};
use crate::report::now;
use crate::selection::{Handle, Keys, Place, Selection, Typed};
use crate::texts;

const FORWARD: bool = true;

impl App {
    pub(super) fn input(&mut self, index: usize, message: &MSG) -> Result<()> {
        if self.visit.is_none() {
            return Ok(());
        }
        if let Some((number, deed)) = asked(message) {
            return self.act_on_part(index, number, deed);
        }
        let position = message.lParam.0;
        let at = Point::new(i32::from(position as i16), i32::from((position >> 16) as i16));
        // The thirtieth bit says that the key was down before.
        let is_repeat = position & (1 << 30) != 0;
        match message.message {
            WM_MOUSEMOVE => {
                self.keep_pace();
                self.point(index, at)
            }
            WM_LBUTTONDOWN => self.press(index, at, 1),
            WM_LBUTTONUP => self.release(index, at),
            WM_LBUTTONDBLCLK => self.press(index, at, 2),
            WM_RBUTTONUP => self.step_back(),
            WM_KEYDOWN | WM_SYSKEYDOWN => self.key(VIRTUAL_KEY(message.wParam.0 as u16), is_repeat),
            WM_CHAR if self.is_typing() => self.type_letter(message.wParam.0 as u16),
            WM_CHAR => self.letter(char::from_u32(message.wParam.0 as u32).unwrap_or_default()),
            COMPOSED => self.hear_input_method(),
            // The keys that change how an area is drawn work at once, without waiting for the pointer.
            WM_KEYUP | WM_SYSKEYUP => self.repeat_drag(),
            _ => Ok(()),
        }
    }

    /// Draws one monitor anew, with the words that belong to it.
    pub(super) fn refresh(&mut self, index: usize, pointer: Option<Point>) -> Result<()> {
        let style = self.visit.as_ref().map_or("", |visit| self.style_name(visit));
        let Some(visit) = &mut self.visit else { return Ok(()) };
        let words = Words {
            style,
            typed: visit.typed.as_deref(),
            notation: notation(self.settings.get(&key::COLOR_FORMAT)),
            has_bar: visit.purpose == Purpose::Area,
            is_measuring: visit.is_measuring,
        };
        let drawing = visit.drawing.as_mut().filter(|drawing| drawing.index == index);
        let mut drawn = Drawn { is_picking: visit.is_picking, ..Drawn::default() };
        if let Some(drawing) = drawing {
            (drawn.controller, drawn.typing) = (Some(&mut drawing.controller), drawing.typing.as_ref());
        }
        let slot = &mut self.slots[index];
        slot.curtain.update(&self.easel, &slot.selection, pointer, words, drawn)
    }

    /// Where the pointer is on a monitor.
    pub(super) fn pointer_on(&self, index: usize) -> Point {
        let place = self.slots[index].curtain.monitor.place;
        monitors::pointer().moved(-place.left, -place.top)
    }

    /// Nothing is pressed: shows what a click would take.
    pub(super) fn aim(&mut self, pointer: Point) -> Result<()> {
        let Some(visit) = &mut self.visit else { return Ok(()) };
        let active = visit.active;
        for index in 0..self.slots.len() {
            let slot = &mut self.slots[index];
            let monitor = &slot.curtain.monitor;
            let place = monitor.place;
            let at = pointer.moved(-place.left, -place.top);
            let is_here = place.contains(pointer) && index == active;
            let Some(visit) = &mut self.visit else { return Ok(()) };
            if is_here && !visit.is_dragging {
                let windows: Vec<Area> =
                    visit.windows.iter().map(|window| window.place.moved(-place.left, -place.top)).collect();
                let map = visit.elements[index].as_ref().filter(|_| visit.purpose != Purpose::Window);
                let elements = |bounds: Area| map.map_or_else(Vec::new, |map| boxes(map, at, bounds));
                let (mut found, preferred) = candidates::at(at, monitor.bounds(), monitor.scale, &windows, elements);
                let mut level = preferred;
                if visit.purpose == Purpose::Window {
                    found.retain(|candidate| candidate.kind != Kind::Element);
                    level = 0;
                }
                // Another level stays for as long as the pointer is over the same things.
                if found != visit.found {
                    (visit.found, visit.level) = (found, level);
                }
                slot.selection.aim(visit.found.get(visit.level).map(|candidate| candidate.area));
            } else if !is_here {
                slot.selection.aim(None);
            }
            self.refresh(index, is_here.then_some(at))?;
        }
        Ok(())
    }

    /// Something larger or smaller under the pointer.
    fn change_level(&mut self, is_forward: bool) -> Result<()> {
        let Some(visit) = &mut self.visit else { return Ok(()) };
        let last = visit.found.len().saturating_sub(1);
        visit.level = if is_forward { (visit.level + 1).min(last) } else { visit.level.saturating_sub(1) };
        self.report.say("level", &[now(), visit.level as i64, visit.found.len() as i64]);
        self.aim(monitors::pointer())
    }

    fn point(&mut self, index: usize, at: Point) -> Result<()> {
        if self.drag_mark(at)? {
            return Ok(());
        }
        let cursor = self.mark_cursor(index, at);
        let Some(visit) = &mut self.visit else { return Ok(()) };
        if visit.is_dragging {
            let active = visit.active;
            let slot = &mut self.slots[active];
            slot.selection.drag(at, held_keys());
            let within = at.within(slot.curtain.monitor.bounds());
            if slot.selection.area().is_some() {
                self.show_sheet(None)?;
            }
            return self.refresh(active, Some(within));
        }
        if !self.slots.iter().any(|slot| slot.selection.is_chosen()) {
            visit.active = index;
        }
        let is_picking = visit.is_picking;
        let slot = &mut self.slots[index];
        let place = slot.curtain.place(&slot.selection, at);
        if slot.curtain.is_on_bar(at) {
            set_cursor(None);
        } else if is_picking {
            set_cursor(Some(Place::Outside));
        } else if let Some(cursor) = cursor.filter(|_| place == Place::Inside) {
            set_mark_cursor(cursor);
        } else {
            set_cursor(Some(place));
        }
        slot.curtain.hover(&self.easel, at)?;
        if slot.selection.is_chosen() {
            return if is_picking { self.refresh(index, Some(at)) } else { Ok(()) };
        }
        let place = slot.curtain.monitor.place;
        self.aim(at.moved(place.left, place.top))
    }

    fn press(&mut self, index: usize, at: Point, clicks: u32) -> Result<()> {
        let Some(visit) = &mut self.visit else { return Ok(()) };
        if self.slots[index].curtain.is_on_bar(at) {
            return Ok(());
        }
        self.slots[index].curtain.put_keyboard_on(&self.easel, None)?;
        visit.is_measuring = false;
        if visit.is_picking {
            return self.pick_color(index, at);
        }
        let place = self.slots[index].curtain.place(&self.slots[index].selection, at);
        if self.slots[index].selection.is_chosen() {
            // While a text is typed, every click belongs to it, also one that ends it.
            if (place == Place::Inside || self.is_typing()) && self.press_mark(index, at, clicks)? {
                // SAFETY: The window belongs to this thread.
                unsafe { SetCapture(self.slots[index].curtain.window) };
                return Ok(());
            }
            if clicks == 2 && place == Place::Inside {
                return self.accept(Wish::Copy);
            }
        }
        if place == Place::Outside && self.slots.iter().any(|slot| slot.selection.is_chosen()) {
            // A stray click must not throw away what has been drawn.
            if is_down(VK_SHIFT) {
                self.keep_area()?;
            } else if self.is_marking() {
                return Ok(());
            }
        }
        // There is one selection, wherever it is.
        for other in 0..self.slots.len() {
            let slot = &mut self.slots[other];
            if other != index && slot.selection.is_chosen() {
                let monitor = &slot.curtain.monitor;
                slot.selection = Selection::new(monitor.bounds(), (3.0 * monitor.scale) as i32);
                self.refresh(other, None)?;
            }
        }
        let slot = &mut self.slots[index];
        let place = slot.curtain.place(&slot.selection, at);
        slot.selection.press(at, place);
        // SAFETY: The window belongs to this thread.
        unsafe { SetCapture(slot.curtain.window) };
        if let Some(visit) = &mut self.visit {
            (visit.active, visit.is_dragging, visit.typed) = (index, true, None);
        }
        self.show_sheet(None)?;
        self.refresh(index, Some(at))
    }

    fn release(&mut self, index: usize, at: Point) -> Result<()> {
        if self.release_mark(at)? {
            // SAFETY: Only gives up what `press` has taken.
            let _ = unsafe { ReleaseCapture() };
            return Ok(());
        }
        let Some(visit) = &mut self.visit else { return Ok(()) };
        if !visit.is_dragging {
            if let Some(pick) = self.slots[index].curtain.pick_at(at) {
                return self.pick(pick);
            }
            let button = self.slots[index].curtain.button_at(at);
            return button.map_or(Ok(()), |button| self.push(button));
        }
        visit.is_dragging = false;
        visit.is_drawn_by_keys = false;
        // SAFETY: Only gives up what `press` has taken.
        let _ = unsafe { ReleaseCapture() };
        let slot = &mut self.slots[index];
        // Who is quick has moved on since the last message about the pointer.
        slot.selection.drag(at, held_keys());
        let candidate = slot.selection.candidate();
        slot.selection.release();
        // A click on a window means that window, and not just the place where it is.
        let found = visit.found.get(visit.level).filter(|found| Some(found.area) == candidate);
        visit.taken = found.filter(|_| slot.selection.area() == candidate).and_then(|found| match found.kind {
            Kind::Window(window) => visit.windows.get(window).map(|window| window.handle),
            _ => None,
        });
        if slot.selection.is_chosen() {
            return self.go_on(index, Some(at));
        }
        set_cursor(Some(slot.curtain.place(&slot.selection, at)));
        self.refresh(index, Some(at))
    }

    /// Something has been selected.
    pub(super) fn go_on(&mut self, index: usize, pointer: Option<Point>) -> Result<()> {
        if let Some(wish) = self.visit.as_ref().and_then(|visit| visit.purpose.wish()) {
            return self.accept(wish);
        }
        let slot = &self.slots[index];
        if let Some(at) = pointer {
            set_cursor(Some(slot.curtain.place(&slot.selection, at)));
        }
        let words = slot.selection.area().map(selected).unwrap_or_default();
        self.announce(&words, false);
        self.refresh(index, pointer)
    }

    fn repeat_drag(&mut self) -> Result<()> {
        let Some(visit) = self.visit.as_ref().filter(|visit| visit.is_dragging) else { return Ok(()) };
        let place = self.slots[visit.active].curtain.monitor.place;
        self.point(visit.active, monitors::pointer().moved(-place.left, -place.top))
    }

    // MARK: The keyboard

    fn key(&mut self, key: VIRTUAL_KEY, is_repeat: bool) -> Result<()> {
        if self.is_typing() {
            return self.type_into_mark(key);
        }
        let Some(visit) = &mut self.visit else { return Ok(()) };
        let index = visit.active;
        let is_chosen = self.slots[index].selection.is_chosen();
        if visit.typed.is_some() {
            return self.type_key(key);
        }
        let (is_picking, is_explained) = (visit.is_picking, visit.sheet.is_some_and(|sheet| sheet != Sheet::Few));
        if is_explained && key == VK_ESCAPE {
            return self.show_sheet(None);
        }
        if is_chosen && key == VK_TAB {
            return self.walk(index, !is_down(VK_SHIFT));
        }
        if is_chosen && self.press_in_bars(index, key, is_repeat)? {
            return Ok(());
        }
        // The arrows move the pointer while a color is picked.
        if is_chosen && !is_picking && self.mark_key(key, is_repeat)? {
            return Ok(());
        }
        let Some(visit) = &mut self.visit else { return Ok(()) };
        let is_chosen = is_chosen && !is_picking;
        let step = if is_down(VK_SHIFT) { 10 } else { 1 };
        let arrow = match key {
            VK_LEFT => Some((-step, 0)),
            VK_RIGHT => Some((step, 0)),
            VK_UP => Some((0, -step)),
            VK_DOWN => Some((0, step)),
            _ => None,
        };
        match key {
            VK_ESCAPE => self.step_back(),
            VK_RETURN | VK_SPACE if is_picking => {
                let at = self.pointer_on(index);
                self.pick_color(index, at)
            }
            VK_RETURN if is_chosen => self.accept(Wish::Copy),
            VK_RETURN if visit.is_drawn_by_keys => self.release_by_key(index),
            VK_RETURN if !visit.is_dragging => {
                visit.taken = None;
                let wish = visit.purpose.wish().unwrap_or(Wish::Copy);
                let slot = &mut self.slots[index];
                slot.selection.select(slot.curtain.monitor.bounds());
                self.accept(wish)
            }
            VK_TAB if !visit.is_dragging && !is_chosen => {
                self.change_level(!is_down(VK_SHIFT) == FORWARD)?;
                self.announce(&self.words_at_pointer(), false);
                Ok(())
            }
            VK_SPACE if is_repeat => Ok(()),
            // Without a mouse, Space puts the button down, and at the same place up again.
            VK_SPACE if visit.is_drawn_by_keys && self.slots[index].selection.area().is_none() => {
                self.release_by_key(index)
            }
            VK_SPACE if !visit.is_dragging && !is_chosen => {
                visit.is_drawn_by_keys = true;
                let at = self.pointer_on(index);
                self.press(index, at, 1)
            }
            VK_SHIFT | VK_MENU | VK_SPACE => self.repeat_drag(),
            _ => {
                let Some((dx, dy)) = arrow else { return Ok(()) };
                if !is_chosen {
                    self.move_pointer(dx, dy);
                    self.tell_later(Rest::Pointer);
                    return Ok(());
                }
                visit.taken = None;
                let slot = &mut self.slots[index];
                if is_down(VK_CONTROL) {
                    slot.selection.stretch(dx, dy);
                    self.tell_later(Rest::Size);
                } else {
                    slot.selection.nudge(dx, dy);
                    self.tell_later(Rest::Place);
                }
                self.refresh(index, None)
            }
        }
    }

    fn release_by_key(&mut self, index: usize) -> Result<()> {
        let place = self.slots[index].curtain.monitor.place;
        self.release(index, monitors::pointer().moved(-place.left, -place.top))
    }

    /// Whatever the keyboard makes of the keys.
    fn letter(&mut self, letter: char) -> Result<()> {
        let Some(visit) = &mut self.visit else { return Ok(()) };
        let index = visit.active;
        let is_chosen = self.slots[index].selection.is_chosen();
        if let Some(typed) = &mut visit.typed {
            if Typed::is_part(letter) && typed.chars().count() < Typed::LONGEST {
                typed.push(if "xX*".contains(letter) { '×' } else { letter });
                return self.refresh(index, None);
            }
            return Ok(());
        }
        // With Control, C arrives as the third control character.
        let letter = letter.to_ascii_lowercase();
        if is_chosen && let Some(tool) = screenshot_marks::tool_for(letter) {
            return self.choose_tool(tool);
        }
        match letter {
            '?' => {
                let sheet = if is_chosen { Sheet::AllAfter } else { Sheet::AllBefore };
                let is_open = visit.sheet == Some(sheet);
                if !is_open {
                    self.announce(&sheet.told().join("\n"), true);
                }
                self.show_sheet((!is_open).then_some(sheet))
            }
            'c' | '\u{3}' if is_chosen => self.accept(Wish::Copy),
            's' | '\u{13}' if is_chosen => self.accept(Wish::Save),
            'f' if is_chosen => self.change_style(),
            'o' if is_chosen => self.accept(Wish::Read),
            't' if is_chosen => self.accept(Wish::Translate),
            'p' if is_chosen => self.accept(Wish::Pin),
            'l' if is_chosen => self.accept(Wish::Roll),
            'e' if is_chosen => self.accept(Wish::Edit),
            'r' if is_chosen => self.accept(Wish::Record),
            'i' if is_chosen => self.toggle_picking(),
            'o' if !visit.is_dragging && visit.purpose != Purpose::Window => self.change_purpose(Purpose::Text),
            't' if !visit.is_dragging && visit.purpose != Purpose::Window => self.change_purpose(Purpose::Translation),
            'r' if !visit.is_dragging && visit.purpose != Purpose::Window => self.change_purpose(Purpose::Record),
            'm' if !visit.is_dragging && !is_chosen => {
                visit.is_measuring = !visit.is_measuring;
                let at = self.pointer_on(index);
                self.refresh(index, Some(at))?;
                self.announce(&self.words_at_pointer(), false);
                Ok(())
            }
            'd' if is_chosen => self.type_size(),
            'c' if !visit.is_dragging => self.copy_color(index),
            _ => Ok(()),
        }
    }

    pub(super) fn type_size(&mut self) -> Result<()> {
        let Some(visit) = &mut self.visit else { return Ok(()) };
        (visit.typed, visit.taken) = (Some(String::new()), None);
        let index = visit.active;
        self.refresh(index, None)
    }

    /// The keys that are no letters, while a size is typed.
    fn type_key(&mut self, key: VIRTUAL_KEY) -> Result<()> {
        let Some(visit) = &mut self.visit else { return Ok(()) };
        let index = visit.active;
        match key {
            VK_ESCAPE => visit.typed = None,
            VK_BACK => {
                visit.typed.as_mut().map(String::pop);
            }
            VK_RETURN => {
                if let Some(wanted) = visit.typed.take().as_deref().and_then(Typed::read) {
                    self.slots[index].selection.resize(wanted);
                }
            }
            _ => return Ok(()),
        }
        self.refresh(index, None)
    }

    pub(super) fn show_sheet(&mut self, sheet: Option<Sheet>) -> Result<()> {
        let Some(visit) = &mut self.visit else { return Ok(()) };
        if visit.sheet == sheet {
            return Ok(());
        }
        visit.sheet = sheet;
        let active = visit.active;
        for (index, slot) in self.slots.iter_mut().enumerate() {
            slot.curtain.explain(&self.easel, sheet.filter(|_| index == active))?;
        }
        Ok(())
    }

    // MARK: What to do with it

    pub(super) fn push(&mut self, button: Button) -> Result<()> {
        match button {
            Button::Tool(tool) => self.choose_tool(tool),
            Button::Color => self.toggle_picking(),
            Button::Undo => self.undo(),
            Button::Read => self.accept(Wish::Read),
            Button::Translate => self.accept(Wish::Translate),
            Button::Pin => self.accept(Wish::Pin),
            Button::Roll => self.accept(Wish::Roll),
            Button::Record => self.accept(Wish::Record),
            Button::Edit => self.accept(Wish::Edit),
            Button::Style => self.change_style(),
            Button::Save => self.accept(Wish::Save),
            Button::Cancel => self.end(),
            Button::Copy => self.accept(Wish::Copy),
        }
    }

    /// First what is chosen, then what has been drawn, and then the whole selection.
    fn step_back(&mut self) -> Result<()> {
        if self.is_typing() {
            return self.end_typing();
        }
        let Some(visit) = &mut self.visit else { return Ok(()) };
        if visit.is_picking || visit.is_measuring {
            (visit.is_picking, visit.is_measuring) = (false, false);
            let index = visit.active;
            let at = self.pointer_on(index);
            return self.refresh(index, Some(at));
        }
        if self.step_back_from_marks()? { Ok(()) } else { self.end() }
    }

    /// Before something is selected: from now on it is going to be read, translated or recorded, or not any more.
    fn change_purpose(&mut self, wanted: Purpose) -> Result<()> {
        let Some(visit) = &mut self.visit else { return Ok(()) };
        visit.purpose = if visit.purpose == wanted { Purpose::Area } else { wanted };
        visit.is_measuring = false;
        let (active, purpose) = (visit.active, visit.purpose);
        self.prepare_for(purpose);
        self.slots[active].curtain.say(&self.easel, purpose.hint().map(|hint| (hint.get(), "")))?;
        self.announce(purpose.hint().unwrap_or(texts::SELECT).get(), false);
        self.show_sheet(None)?;
        self.aim(monitors::pointer())
    }

    /// The area that is selected stays, and another one is going to be drawn.
    fn keep_area(&mut self) -> Result<()> {
        let chosen = self.slots.iter().position(|slot| slot.selection.is_chosen());
        let area = chosen.and_then(|index| Some((index, self.slots[index].selection.area()?)));
        let (Some(visit), Some((index, area))) = (&mut self.visit, area) else { return Ok(()) };
        visit.others.push((index, area));
        let areas: Vec<Area> = visit.others.iter().filter(|(on, _)| *on == index).map(|(_, area)| *area).collect();
        self.slots[index].curtain.show_others(&self.easel, &areas)
    }

    fn change_style(&mut self) -> Result<()> {
        let Some(visit) = &mut self.visit else { return Ok(()) };
        let current = visit.style.unwrap_or_else(|| self.settings.get(&key::STYLE));
        let index = OutputStyle::ALL.iter().position(|style| *style == current).unwrap_or(0);
        let next = OutputStyle::ALL[(index + 1) % OutputStyle::ALL.len()];
        visit.style = Some(next);
        let active = visit.active;
        // With the keyboard on its button everybody hears that from the button.
        if self.slots[active].curtain.stop() != Some(Stop::Button(Button::Style)) {
            self.announce(name(next), false);
        }
        self.refresh(active, None)
    }

    /// Of the look that the image is going to have.
    pub(super) fn style_name(&self, visit: &Visit) -> &'static str {
        name(visit.style.unwrap_or_else(|| self.settings.get(&key::STYLE)))
    }

    fn accept(&mut self, wish: Wish) -> Result<()> {
        self.end_typing()?;
        let chosen = self.slots.iter().position(|slot| slot.selection.is_chosen());
        let area = chosen.and_then(|index| Some((index, self.slots[index].selection.area()?)));
        let Some((index, area)) = area else { return Ok(()) };
        let pixels = self.shot(index, area).map(|shot| shot.pixels);
        self.hand_on(index, area, pixels, wish)
    }

    /// An area of a frozen monitor, without anything that was drawn on it.
    pub(super) fn shot(&self, index: usize, area: Area) -> Option<Shot> {
        let curtain = &self.slots[index].curtain;
        let pixels = pixels(&self.easel.gpu, curtain.frozen()?, area)?;
        let (width, height) = (area.width() as u32, area.height() as u32);
        Some(Shot { pixels, width, height, scale: curtain.monitor.scale.into(), is_shaped: false })
    }

    /// The color of the pixel under the pointer, as text.
    fn copy_color(&mut self, index: usize) -> Result<()> {
        let at = self.pointer_on(index);
        let is_measuring = self.visit.as_ref().is_some_and(|visit| visit.is_measuring);
        let curtain = &mut self.slots[index].curtain;
        let name = if is_measuring {
            curtain.measure(&self.easel, at)?
        } else {
            let color = curtain.color(&self.easel, at);
            color.map(|[red, green, blue]| notation(self.settings.get(&key::COLOR_FORMAT)).format(red, green, blue))
        };
        let Some(name) = name else { return Ok(()) };
        if self.leaves_clipboard || copy_text(self.window, &name) {
            self.report.note("color", &name);
            self.end()?;
            self.tell(&texts::COLOR_COPIED.with(&name), index)?;
        }
        Ok(())
    }
}

/// What the finder of elements has at a point.
fn boxes(map: &screenshot_image::ElementMap, at: Point, bounds: Area) -> Vec<Area> {
    let limit =
        screenshot_image::Rect { x: bounds.left, y: bounds.top, width: bounds.width(), height: bounds.height() };
    let area = |found: screenshot_image::Rect| Area {
        left: found.x,
        top: found.y,
        right: found.x + found.width,
        bottom: found.y + found.height,
    };
    map.at(at.x, at.y, limit).into_iter().map(area).collect()
}

fn name(style: OutputStyle) -> &'static str {
    match style {
        OutputStyle::Transparent => texts::TRANSPARENT.get(),
        OutputStyle::Backdrop => texts::BACKDROP.get(),
        OutputStyle::Plain => texts::PLAIN.get(),
    }
}

fn notation(format: ColorFormat) -> ColorNotation {
    match format {
        ColorFormat::Hex => ColorNotation::Hex,
        ColorFormat::Rgb => ColorNotation::Rgb,
        ColorFormat::Oklch => ColorNotation::Oklch,
    }
}

pub(super) fn is_down(key: VIRTUAL_KEY) -> bool {
    // SAFETY: Only asks.
    unsafe { GetKeyState(key.0.into()) < 0 }
}

fn held_keys() -> Keys {
    Keys { is_square: is_down(VK_SHIFT), is_centered: is_down(VK_MENU), is_moving: is_down(VK_SPACE) }
}

fn set_mark_cursor(cursor: Cursor) {
    show_cursor(match cursor {
        Cursor::Cross => IDC_CROSS,
        Cursor::Text => IDC_IBEAM,
        Cursor::Grab | Cursor::Grabbing | Cursor::Resize(MarkDirection::Any) => IDC_SIZEALL,
        Cursor::Resize(MarkDirection::Top | MarkDirection::Bottom) => IDC_SIZENS,
        Cursor::Resize(MarkDirection::Left | MarkDirection::Right) => IDC_SIZEWE,
        Cursor::Resize(MarkDirection::TopLeft | MarkDirection::BottomRight) => IDC_SIZENWSE,
        Cursor::Resize(MarkDirection::TopRight | MarkDirection::BottomLeft) => IDC_SIZENESW,
    });
}

/// None stands for a button.
fn set_cursor(place: Option<Place>) {
    show_cursor(match place {
        None => IDC_ARROW,
        Some(Place::Outside) => IDC_CROSS,
        Some(Place::Inside) => IDC_SIZEALL,
        Some(Place::Handle(Handle { across: 0, .. })) => IDC_SIZENS,
        Some(Place::Handle(Handle { down: 0, .. })) => IDC_SIZEWE,
        Some(Place::Handle(Handle { across, down })) if across == down => IDC_SIZENWSE,
        Some(Place::Handle(_)) => IDC_SIZENESW,
    });
}

fn show_cursor(name: PCWSTR) {
    // SAFETY: These cursors belong to the system.
    unsafe {
        SetCursor(LoadCursorW(None, name).ok());
    }
}
