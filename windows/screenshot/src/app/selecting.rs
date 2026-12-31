//! What the pointer and the keyboard do while something is selected.

use screenshot_image::ColorNotation;
use screenshot_settings::{ColorFormat, OutputStyle, key};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, VIRTUAL_KEY, VK_BACK, VK_CONTROL, VK_DOWN, VK_ESCAPE, VK_LEFT, VK_MENU,
    VK_RETURN, VK_RIGHT, VK_SHIFT, VK_SPACE, VK_TAB, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    IDC_ARROW, IDC_CROSS, IDC_SIZEALL, IDC_SIZENESW, IDC_SIZENS, IDC_SIZENWSE, IDC_SIZEWE, LoadCursorW, MSG, SetCursor,
    WM_CHAR, WM_KEYDOWN, WM_KEYUP, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_RBUTTONUP,
    WM_SYSKEYDOWN, WM_SYSKEYUP,
};
use windows::core::Result;

use super::App;
use super::delivery::Wish;
use super::visit::Purpose;
use crate::candidates::{self, Kind};
use crate::geometry::{Area, Point};
use crate::monitors;
use crate::output::copy_text;
use crate::overlay::{Button, Sheet, Words, pixels};
use crate::report::now;
use crate::selection::{Handle, Keys, Place, Selection, Typed};
use crate::texts;

const FORWARD: bool = true;

impl App {
    pub(super) fn input(&mut self, index: usize, message: &MSG) -> Result<()> {
        if self.visit.is_none() {
            return Ok(());
        }
        let position = message.lParam.0;
        let at = Point::new(i32::from(position as i16), i32::from((position >> 16) as i16));
        // The thirtieth bit says that the key was down before.
        let is_repeat = position & (1 << 30) != 0;
        match message.message {
            WM_MOUSEMOVE => self.point(index, at),
            WM_LBUTTONDOWN => self.press(index, at),
            WM_LBUTTONUP => self.release(index, at),
            WM_LBUTTONDBLCLK if self.slots[index].selection.is_chosen() => self.accept(Wish::Copy),
            WM_LBUTTONDBLCLK => self.press(index, at),
            WM_RBUTTONUP => self.end(),
            WM_KEYDOWN | WM_SYSKEYDOWN => self.key(VIRTUAL_KEY(message.wParam.0 as u16), is_repeat),
            WM_CHAR => self.letter(char::from_u32(message.wParam.0 as u32).unwrap_or_default()),
            // The keys that change how an area is drawn work at once, without waiting for the pointer.
            WM_KEYUP | WM_SYSKEYUP => self.repeat_drag(),
            _ => Ok(()),
        }
    }

    /// Draws one monitor anew, with the words that belong to it.
    fn refresh(&mut self, index: usize, pointer: Option<Point>) -> Result<()> {
        let Some(visit) = &self.visit else { return Ok(()) };
        let words = Words {
            style: name(visit.style.unwrap_or_else(|| self.settings.get(&key::STYLE))),
            typed: visit.typed.as_deref(),
            notation: notation(self.settings.get(&key::COLOR_FORMAT)),
        };
        let slot = &mut self.slots[index];
        slot.curtain.update(&self.easel, &slot.selection, pointer, words)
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
                let map = visit.elements[index].as_ref().filter(|_| visit.purpose == Purpose::Area);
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
        let slot = &mut self.slots[index];
        let place = if slot.curtain.is_on_bar(at) { None } else { Some(slot.curtain.place(&slot.selection, at)) };
        set_cursor(place);
        slot.curtain.hover(&self.easel, slot.curtain.button_at(at))?;
        if slot.selection.is_chosen() {
            return Ok(());
        }
        let place = slot.curtain.monitor.place;
        self.aim(at.moved(place.left, place.top))
    }

    fn press(&mut self, index: usize, at: Point) -> Result<()> {
        if self.visit.is_none() || self.slots[index].curtain.is_on_bar(at) {
            return Ok(());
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
        let Some(visit) = &mut self.visit else { return Ok(()) };
        if !visit.is_dragging {
            return match self.slots[index].curtain.button_at(at) {
                Some(Button::Copy) => self.accept(Wish::Copy),
                Some(Button::Save) => self.accept(Wish::Save),
                Some(Button::Style) => self.change_style(),
                Some(Button::Cancel) => self.end(),
                None => Ok(()),
            };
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
        if visit.purpose == Purpose::Window && slot.selection.is_chosen() {
            return self.accept(Wish::Copy);
        }
        set_cursor(Some(slot.curtain.place(&slot.selection, at)));
        self.refresh(index, Some(at))
    }

    fn repeat_drag(&mut self) -> Result<()> {
        let Some(visit) = self.visit.as_ref().filter(|visit| visit.is_dragging) else { return Ok(()) };
        let place = self.slots[visit.active].curtain.monitor.place;
        self.point(visit.active, monitors::pointer().moved(-place.left, -place.top))
    }

    // MARK: The keyboard

    fn key(&mut self, key: VIRTUAL_KEY, is_repeat: bool) -> Result<()> {
        let Some(visit) = &mut self.visit else { return Ok(()) };
        let index = visit.active;
        let is_chosen = self.slots[index].selection.is_chosen();
        if visit.typed.is_some() {
            return self.type_key(key);
        }
        let step = if is_down(VK_SHIFT) { 10 } else { 1 };
        let arrow = match key {
            VK_LEFT => Some((-step, 0)),
            VK_RIGHT => Some((step, 0)),
            VK_UP => Some((0, -step)),
            VK_DOWN => Some((0, step)),
            _ => None,
        };
        match key {
            VK_ESCAPE if visit.sheet.is_some_and(|sheet| sheet != Sheet::Few) => self.show_sheet(None),
            VK_ESCAPE => self.end(),
            VK_RETURN if is_chosen => self.accept(Wish::Copy),
            VK_RETURN if visit.is_drawn_by_keys => self.release_by_key(index),
            VK_RETURN if !visit.is_dragging => {
                visit.taken = None;
                let slot = &mut self.slots[index];
                slot.selection.select(slot.curtain.monitor.bounds());
                self.accept(Wish::Copy)
            }
            VK_TAB if !visit.is_dragging && !is_chosen => self.change_level(!is_down(VK_SHIFT) == FORWARD),
            VK_SPACE if is_repeat => Ok(()),
            // Without a mouse, Space puts the button down, and at the same place up again.
            VK_SPACE if visit.is_drawn_by_keys && self.slots[index].selection.area().is_none() => {
                self.release_by_key(index)
            }
            VK_SPACE if !visit.is_dragging && !is_chosen => {
                visit.is_drawn_by_keys = true;
                let place = self.slots[index].curtain.monitor.place;
                self.press(index, monitors::pointer().moved(-place.left, -place.top))
            }
            VK_SHIFT | VK_MENU | VK_SPACE => self.repeat_drag(),
            _ => {
                let Some((dx, dy)) = arrow else { return Ok(()) };
                if !is_chosen {
                    self.move_pointer(dx, dy);
                    return Ok(());
                }
                visit.taken = None;
                let slot = &mut self.slots[index];
                if is_down(VK_CONTROL) {
                    slot.selection.stretch(dx, dy);
                } else {
                    slot.selection.nudge(dx, dy);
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
        match letter.to_ascii_lowercase() {
            '?' => {
                let sheet = if is_chosen { Sheet::AllAfter } else { Sheet::AllBefore };
                let is_open = visit.sheet == Some(sheet);
                self.show_sheet((!is_open).then_some(sheet))
            }
            'c' | '\u{3}' if is_chosen => self.accept(Wish::Copy),
            's' | '\u{13}' if is_chosen => self.accept(Wish::Save),
            'f' if is_chosen => self.change_style(),
            'd' if is_chosen => {
                visit.typed = Some(String::new());
                visit.taken = None;
                self.refresh(index, None)
            }
            'c' if !visit.is_dragging => self.copy_color(index),
            _ => Ok(()),
        }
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

    fn change_style(&mut self) -> Result<()> {
        let Some(visit) = &mut self.visit else { return Ok(()) };
        let current = visit.style.unwrap_or_else(|| self.settings.get(&key::STYLE));
        let index = OutputStyle::ALL.iter().position(|style| *style == current).unwrap_or(0);
        visit.style = Some(OutputStyle::ALL[(index + 1) % OutputStyle::ALL.len()]);
        let active = visit.active;
        self.refresh(active, None)
    }

    fn accept(&mut self, wish: Wish) -> Result<()> {
        let chosen = self.slots.iter().position(|slot| slot.selection.is_chosen());
        let area = chosen.and_then(|index| Some((index, self.slots[index].selection.area()?)));
        let Some((index, area)) = area else { return Ok(()) };
        let picture = self.slots[index].curtain.frozen();
        let pixels = picture.and_then(|picture| pixels(&self.easel.gpu, picture, area));
        self.hand_on(index, area, pixels, wish)
    }

    /// The color of the pixel under the pointer, as text.
    fn copy_color(&mut self, index: usize) -> Result<()> {
        let curtain = &self.slots[index].curtain;
        let place = curtain.monitor.place;
        let at = monitors::pointer().moved(-place.left, -place.top);
        let Some([red, green, blue]) = curtain.color(&self.easel, at) else { return Ok(()) };
        let name = notation(self.settings.get(&key::COLOR_FORMAT)).format(red, green, blue);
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

fn is_down(key: VIRTUAL_KEY) -> bool {
    // SAFETY: Only asks.
    unsafe { GetKeyState(key.0.into()) < 0 }
}

fn held_keys() -> Keys {
    Keys { is_square: is_down(VK_SHIFT), is_centered: is_down(VK_MENU), is_moving: is_down(VK_SPACE) }
}

/// None stands for a button.
fn set_cursor(place: Option<Place>) {
    let name = match place {
        None => IDC_ARROW,
        Some(Place::Outside) => IDC_CROSS,
        Some(Place::Inside) => IDC_SIZEALL,
        Some(Place::Handle(Handle { across: 0, .. })) => IDC_SIZENS,
        Some(Place::Handle(Handle { down: 0, .. })) => IDC_SIZEWE,
        Some(Place::Handle(Handle { across, down })) if across == down => IDC_SIZENWSE,
        Some(Place::Handle(_)) => IDC_SIZENESW,
    };
    // SAFETY: These cursors belong to the system.
    unsafe {
        SetCursor(LoadCursorW(None, name).ok());
    }
}
