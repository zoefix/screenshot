//! What the mouse and the keyboard do to a pinned image.

use std::ops::ControlFlow;

use screenshot_reading::Pointed;
use windows::Win32::Foundation::{HWND, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, GetKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP,
    ReleaseCapture, SendInput, SetCapture, VIRTUAL_KEY, VK_0, VK_ADD, VK_C, VK_CONTROL, VK_DOWN, VK_E, VK_ESCAPE,
    VK_LEFT, VK_MENU, VK_NUMPAD0, VK_O, VK_OEM_MINUS, VK_OEM_PLUS, VK_RIGHT, VK_SHIFT, VK_SUBTRACT, VK_UP, VK_W,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, IDC_ARROW, IDC_HAND, IDC_IBEAM, IDC_SIZEALL, LoadCursorW, MSG, SetCursor, WHEEL_DELTA,
    WM_KEYDOWN, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_RBUTTONUP,
    WM_SYSKEYDOWN, WM_TIMER,
};
use windows::core::Result;

use super::board::{
    Board, Deed, GONE_TIMER, GRIP, GRIP_TIMER, LIFT_TIMER, LIGHT_TIMER, MONITOR_TIMER, SHARP, SHARP_TIMER, set_timer,
    stop_timer,
};
use super::menu::{self, Entry};
use super::pose::nearest;
use super::reading::place_of;
use crate::canvas::Easel;
use crate::geometry::Point;
use crate::monitors;

/// What a notch of the wheel does to the size, and to how transparent it is.
const LARGER: f64 = 1.1;
const FAINTER: f32 = 0.1;
/// The left button is down, among the other things that a message about the mouse tells.
const LEFT: usize = 1;
/// A key that no keyboard has.
const NO_KEY: VIRTUAL_KEY = VIRTUAL_KEY(0xE8);

pub fn is_down(key: VIRTUAL_KEY) -> bool {
    // SAFETY: Only asks.
    unsafe { GetKeyState(key.0.into()) < 0 }
}

/// Whether a key is down right now, whatever program has the keyboard.
fn is_held_down(key: VIRTUAL_KEY) -> bool {
    // SAFETY: Only asks.
    unsafe { GetAsyncKeyState(key.0.into()) < 0 }
}

/// Alt alone opens the menu of the program in front as soon as it is let go. Another key in between says that it was
/// meant for something else.
fn hush_alt() {
    let stroke = |flags: KEYBD_EVENT_FLAGS| {
        let input = KEYBDINPUT { wVk: NO_KEY, dwFlags: flags, ..Default::default() };
        INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: input } }
    };
    let strokes = [stroke(KEYBD_EVENT_FLAGS(0)), stroke(KEYEVENTF_KEYUP)];
    // SAFETY: The structures are complete.
    unsafe { SendInput(&strokes, size_of::<INPUT>() as i32) };
}

impl Board {
    /// Returns what somebody else has to do.
    pub fn input(&mut self, easel: &Easel, message: &MSG) -> Result<Option<Deed>> {
        let window = message.hwnd;
        if message.message == WM_TIMER && message.wParam.0 == GONE_TIMER {
            self.leaving.retain(|pin| !pin.owns(window));
            return Ok(Some(Deed::Closed));
        }
        let Some(index) = self.index(window) else { return Ok(None) };
        match message.message {
            WM_TIMER => self.ring(easel, index, window, message.wParam.0),
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => self.press(easel, index, message),
            WM_MOUSEMOVE => self.point(easel, index, message).map(|()| None),
            WM_LBUTTONUP => self.release(easel, index, message),
            WM_RBUTTONUP => {
                let pin = &mut self.pins[index];
                pin.take_keyboard();
                if pin.pointed(place_of(message)) != Pointed::Nothing {
                    return self.ask_about_text(easel, index, message);
                }
                match menu::ask(window, pin.lets_through, pin.words.is_some()) {
                    Some(entry) => self.perform(easel, index, entry),
                    None => Ok(None),
                }
            }
            WM_MOUSEWHEEL => self.wheel(index, message.wParam),
            WM_KEYDOWN | WM_SYSKEYDOWN => self.key(easel, index, VIRTUAL_KEY(message.wParam.0 as u16)),
            _ => Ok(None),
        }
    }

    /// `window` is the one whose timer it is: that of the image, or that of its shadow.
    fn ring(&mut self, easel: &Easel, index: usize, window: HWND, timer: usize) -> Result<Option<Deed>> {
        let pin = &mut self.pins[index];
        match timer {
            LIFT_TIMER => {
                if !pin.step() {
                    stop_timer(window, LIFT_TIMER);
                }
                Ok(None)
            }
            SHARP_TIMER => {
                stop_timer(window, SHARP_TIMER);
                Ok(Some(Deed::Sharpen))
            }
            GRIP_TIMER => {
                let is_wanted = !pin.is_hidden && is_held_down(VK_MENU);
                if is_wanted && pin.pose.place().contains(monitors::pointer()) {
                    hush_alt();
                    self.let_through(easel, index, false)?;
                }
                Ok(None)
            }
            LIGHT_TIMER => {
                stop_timer(window, LIGHT_TIMER);
                pin.words.as_ref().map_or(Ok(()), |words| words.rest()).map(|()| None)
            }
            MONITOR_TIMER => {
                stop_timer(window, MONITOR_TIMER);
                Ok(self.follow(index))
            }
            _ => Ok(None),
        }
    }

    fn perform(&mut self, easel: &Easel, index: usize, entry: Entry) -> Result<Option<Deed>> {
        match entry {
            Entry::Copy => Ok(Some(Deed::Copy)),
            // Once more ends it.
            Entry::Read if self.pins[index].words.take().is_some() => Ok(None),
            Entry::Read => Ok(Some(Deed::Read)),
            Entry::Edit => Ok(Some(Deed::Edit)),
            Entry::Reset => {
                self.pins[index].set_opacity(1.0)?;
                self.zoom(index, 1.0, None);
                Ok(None)
            }
            Entry::LetThrough => {
                let lets_through = self.pins[index].lets_through;
                self.let_through(easel, index, !lets_through)?;
                Ok(None)
            }
            Entry::Close => self.close(easel, index),
            Entry::CloseAll => self.close_all(easel).map(|()| None),
        }
    }

    /// One that lets clicks through cannot ask for them back. Alt does, with the pointer over it. Nobody watches the
    /// keyboard for that: it is enough to look now and then, as long as there is such an image.
    fn let_through(&mut self, easel: &Easel, index: usize, lets_through: bool) -> Result<()> {
        let pin = &mut self.pins[index];
        pin.let_through(easel, lets_through)?;
        if lets_through {
            set_timer(pin.window(), GRIP_TIMER, GRIP);
        }
        Ok(())
    }

    // MARK: The mouse

    fn press(&mut self, easel: &Easel, index: usize, message: &MSG) -> Result<Option<Deed>> {
        let is_on_text = self.pins[index].pointed(place_of(message)) != Pointed::Nothing;
        // The first of two clicks may have been on a word right beside.
        let closes = message.message == WM_LBUTTONDBLCLK && !is_on_text && !self.was_on_text;
        self.was_on_text = is_on_text;
        if closes {
            return self.close(easel, index);
        }
        let index = self.take(index);
        if is_on_text {
            self.press_text(easel, index, message)?;
        } else {
            self.hold(easel, index)?;
        }
        Ok(None)
    }

    /// Somebody works with an image, so it comes to the front of all others. Returns its new number.
    fn take(&mut self, index: usize) -> usize {
        self.look_around();
        let mut pin = self.pins.remove(index);
        pin.land();
        pin.raise();
        pin.take_keyboard();
        // SAFETY: The window belongs to this thread.
        unsafe { SetCapture(pin.window()) };
        self.pins.push(pin);
        self.pins.len() - 1
    }

    fn hold(&mut self, easel: &Easel, index: usize) -> Result<()> {
        let pin = &self.pins[index];
        let (pointer, origin) = (monitors::pointer(), pin.pose.place().origin());
        self.held = Some((pin.id, pointer.moved(-origin.x, -origin.y)));
        self.choose_nothing(easel, index)
    }

    fn point(&mut self, easel: &Easel, index: usize, message: &MSG) -> Result<()> {
        // Something else may have taken the mouse away meanwhile, and nobody tells.
        let is_down = message.wParam.0 & LEFT != 0;
        self.selecting = self.selecting.filter(|_| is_down);
        if self.selecting == Some(self.pins[index].id) {
            return self.drag_text(easel, index, message);
        }
        self.drag(index, message);
        Ok(())
    }

    fn drag(&mut self, index: usize, message: &MSG) {
        let pin = &mut self.pins[index];
        let held = self.held.filter(|(id, _)| *id == pin.id && message.wParam.0 & LEFT != 0);
        let cursor = match pin.pointed(place_of(message)) {
            _ if held.is_some() => IDC_SIZEALL,
            Pointed::Nothing => IDC_ARROW,
            Pointed::Text => IDC_IBEAM,
            Pointed::Target => IDC_HAND,
        };
        // SAFETY: The cursor belongs to the system.
        unsafe { SetCursor(LoadCursorW(None, cursor).ok()) };
        let Some((_, at)) = held else {
            self.held = None;
            return;
        };
        let (pointer, origin) = (monitors::pointer(), pin.pose.place().origin());
        pin.pose.move_by(pointer.x - at.x - origin.x, pointer.y - at.y - origin.y);
        let own = pin.pose.screen().id;
        if let Some(screen) = nearest(&self.screens, pointer).filter(|screen| screen.id != own) {
            // It looks as large on the other monitor, and the same point of it stays under the pointer.
            pin.pose.enter(*screen, Some(pointer));
            let origin = pin.pose.place().origin();
            self.held = Some((pin.id, pointer.moved(-origin.x, -origin.y)));
            set_timer(pin.window(), SHARP_TIMER, SHARP);
        }
        pin.settle();
    }

    fn release(&mut self, easel: &Easel, index: usize, message: &MSG) -> Result<Option<Deed>> {
        // SAFETY: Only gives up what `take` has taken.
        let _ = unsafe { ReleaseCapture() };
        if self.held.take().is_some() {
            self.stay_visible(index);
        }
        if self.selecting.take().is_some() { self.release_text(easel, index, message) } else { Ok(None) }
    }

    fn stay_visible(&mut self, index: usize) {
        let pin = &mut self.pins[index];
        pin.pose.stay_visible(&self.screens);
        pin.settle();
    }

    fn wheel(&mut self, index: usize, parameter: WPARAM) -> Result<Option<Deed>> {
        let notches = f64::from((parameter.0 >> 16) as i16) / f64::from(WHEEL_DELTA);
        let pin = &mut self.pins[index];
        pin.land();
        if is_held_down(VK_MENU) {
            // SAFETY: Only asks.
            if unsafe { GetForegroundWindow() } != pin.window() {
                hush_alt();
            }
            let opacity = pin.opacity() + notches as f32 * FAINTER;
            return pin.set_opacity(opacity).map(|()| None);
        }
        let wanted = pin.pose.zoom() * LARGER.powf(notches);
        self.zoom(index, wanted, Some(monitors::pointer()));
        Ok(None)
    }

    /// The pixels that there are have to do until the size does not change any more.
    fn zoom(&mut self, index: usize, wanted: f64, around: Option<Point>) {
        let pin = &mut self.pins[index];
        pin.land();
        if pin.pose.zoom_to(wanted, around) {
            set_timer(pin.window(), SHARP_TIMER, SHARP);
            self.stay_visible(index);
        }
    }

    // MARK: The keyboard

    fn key(&mut self, easel: &Easel, index: usize, key: VIRTUAL_KEY) -> Result<Option<Deed>> {
        if let ControlFlow::Break(deed) = self.key_for_text(easel, index, key)? {
            return Ok(deed);
        }
        let step = if is_down(VK_SHIFT) { 10 } else { 1 };
        let (dx, dy) = match key {
            VK_LEFT => (-step, 0),
            VK_RIGHT => (step, 0),
            VK_UP => (0, -step),
            VK_DOWN => (0, step),
            _ => return self.command(easel, index, key),
        };
        let pin = &mut self.pins[index];
        pin.land();
        pin.pose.move_by(dx, dy);
        let (own, middle) = (pin.pose.screen().id, pin.pose.middle_pixel());
        if let Some(screen) = nearest(&self.screens, middle).filter(|screen| screen.id != own) {
            pin.pose.enter(*screen, None);
            set_timer(pin.window(), SHARP_TIMER, SHARP);
        }
        self.stay_visible(index);
        Ok(None)
    }

    fn command(&mut self, easel: &Easel, index: usize, key: VIRTUAL_KEY) -> Result<Option<Deed>> {
        let zoom = self.pins[index].pose.zoom();
        let entry = match (key, is_down(VK_CONTROL)) {
            (VK_C, true) => Entry::Copy,
            (VK_O, false) => Entry::Read,
            (VK_E, false) => Entry::Edit,
            (VK_0 | VK_NUMPAD0, true) => Entry::Reset,
            (VK_ESCAPE, _) | (VK_W, true) => Entry::Close,
            (VK_OEM_PLUS | VK_ADD, true) => {
                self.zoom(index, zoom * LARGER * LARGER, None);
                return Ok(None);
            }
            (VK_OEM_MINUS | VK_SUBTRACT, true) => {
                self.zoom(index, zoom / LARGER / LARGER, None);
                return Ok(None);
            }
            _ => return Ok(None),
        };
        self.perform(easel, index, entry)
    }
}
