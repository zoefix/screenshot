//! What the pointer, the keyboard and the clock do to a translation.

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VIRTUAL_KEY, VK_CONTROL, VK_F4, VK_F10,
    VK_MENU, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    IDC_ARROW, IDC_HAND, IDC_SIZEALL, KillTimer, LoadCursorW, MSG, SetCursor, SetTimer, WM_KEYDOWN, WM_KEYUP,
    WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_RBUTTONUP, WM_SYSKEYDOWN, WM_SYSKEYUP, WM_TIMER,
};
use windows::core::Result;

use super::{Around, Deed, Session};
use crate::access::asked;
use crate::canvas::Easel;
use crate::geometry::Point;
use crate::keyboard::{hush_alt, is_down, is_held_down};
use crate::monitors;
use crate::translation::command::Command;
use crate::translation::places::target_at;

const WM_MOUSELEAVE: u32 = 0x02A3;
/// The left button is down, among the other things that a message about the mouse tells.
const LEFT: usize = 1;
/// The bit of a message about a key that says that it was down already.
const REPEATED: isize = 1 << 30;

/// The timers of its window: a second has gone by, the pointer rests, somebody may hold Alt, something has faded, both
/// pictures lie on each other, nothing moves any more, a button has said long enough that it has worked, and the monitors
/// have stopped changing.
pub const SECOND_TIMER: usize = 1;
pub const REST_TIMER: usize = 2;
const PEEK_TIMER: usize = 3;
pub const SWEEP_TIMER: usize = 4;
pub const FOLD_TIMER: usize = 5;
pub const SETTLE_TIMER: usize = 6;
pub const SAID_TIMER: usize = 7;
const MONITOR_TIMER: usize = 8;
/// In milliseconds.
const PEEK: u32 = 80;
const MONITORS: u32 = 500;
/// Around a block, and how far the pointer has to go until it takes the picture along. In points.
const AIR: f32 = 4.0;
const THRESHOLD: f32 = 3.0;

/// The left button is down on the picture, and the pointer was there on the desktop when it was handled last.
#[derive(Debug, Clone, Copy)]
pub struct Press {
    pointer: Point,
    is_dragged: bool,
}

pub fn set_timer(window: HWND, timer: usize, time: u32) {
    // SAFETY: The window belongs to this thread.
    unsafe { SetTimer(Some(window), timer, time, None) };
}

pub fn stop_timer(window: HWND, timer: usize) {
    // SAFETY: As above.
    let _ = unsafe { KillTimer(Some(window), timer) };
}

impl Session {
    pub fn input(&mut self, around: &mut Around<'_>, message: &MSG) -> Result<()> {
        if let Some(card) = self.card.as_mut().filter(|card| card.owns(message.hwnd)) {
            if let Some(deed) = card.input(around.easel, message)? {
                self.act_on_card(around, deed)?;
            }
        } else if message.hwnd == self.bar.window() {
            if let Some(button) = self.bar.input(around.easel, message)? {
                self.press_button(around, button)?;
            }
        } else {
            self.picture_input(around, message)?;
        }
        self.follow(around)
    }

    fn picture_input(&mut self, around: &mut Around<'_>, message: &MSG) -> Result<()> {
        if let Some(asked) = asked(message) {
            return self.answer(around, asked);
        }
        let (easel, window, first, second) = (around.easel, message.hwnd, message.wParam.0, message.lParam.0);
        let at = Point::new(i32::from(second as i16), i32::from((second >> 16) as i16));
        let key = VIRTUAL_KEY(first as u16);
        match message.message {
            WM_TIMER => self.ring(around, first),
            WM_MOUSEMOVE => self.point(easel, window, at, first & LEFT != 0),
            WM_MOUSELEAVE => {
                self.is_tracked = false;
                self.hover(easel, None)
            }
            // The second of two quick clicks means the same as the first one, and would close what that has opened.
            WM_LBUTTONDBLCLK => Ok(()),
            WM_LBUTTONDOWN => {
                self.come_forward();
                self.press = Some(Press { pointer: monitors::pointer(), is_dragged: false });
                // SAFETY: The window belongs to this thread.
                unsafe { SetCapture(window) };
                Ok(())
            }
            WM_LBUTTONUP => {
                // SAFETY: Only gives up what was taken when the button went down.
                let _ = unsafe { ReleaseCapture() };
                match self.press.take() {
                    Some(press) if !press.is_dragged => self.click(easel, self.block_at(window, at)),
                    _ => Ok(()),
                }
            }
            WM_RBUTTONUP => {
                self.close_card(easel, true)?;
                self.come_forward();
                let block = self.block_at(window, at);
                self.open_menu(around, block, monitors::pointer())
            }
            WM_KEYDOWN => self.key(around, key, false, second & REPEATED != 0),
            WM_SYSKEYDOWN => self.key(around, key, true, second & REPEATED != 0),
            WM_KEYUP | WM_SYSKEYUP if key == VK_MENU => self.peek(false),
            _ => Ok(()),
        }
    }

    /// Somebody works with the translation, so it lies above everything else again, and gets the keys.
    pub(super) fn come_forward(&self) {
        // The way back from the settings is another one.
        if self.absence.is_none() {
            self.stage.raise(true);
            self.bar.raise(true);
        }
        self.stage.take_keyboard();
    }

    // MARK: The pointer

    fn block_at(&self, window: HWND, at: Point) -> Option<u32> {
        let pixel = self.stage.pixel_at(window, at, &self.content)?;
        let shown = self.pair.map_or(self.place, |pair| pair.translation).width() as f32;
        let air = AIR * self.ground.scale * self.content.size().0 as f32 / shown;
        target_at(&self.targets, pixel, air)
    }

    fn point(&mut self, easel: &Easel, window: HWND, at: Point, is_pressed: bool) -> Result<()> {
        if !self.is_tracked {
            let size = size_of::<TRACKMOUSEEVENT>() as u32;
            let mut wanted =
                TRACKMOUSEEVENT { cbSize: size, dwFlags: TME_LEAVE, hwndTrack: window, ..Default::default() };
            // SAFETY: The structure is complete, and the window belongs to this thread.
            let _ = unsafe { TrackMouseEvent(&mut wanted) };
            self.is_tracked = true;
            // Without the keyboard nobody tells this window about Alt.
            set_timer(self.stage.window(), PEEK_TIMER, PEEK);
        }
        // Something else may have taken the mouse away meanwhile, and nobody tells.
        self.press.take_if(|_| !is_pressed);
        let is_dragged = self.drag(easel)?;
        let block = if is_dragged { None } else { self.block_at(window, at) };
        let cursor = match block {
            _ if is_dragged => IDC_SIZEALL,
            Some(_) => IDC_HAND,
            None => IDC_ARROW,
        };
        // SAFETY: The cursor belongs to the system.
        unsafe { SetCursor(LoadCursorW(None, cursor).ok()) };
        self.hover(easel, block)
    }

    /// Everything follows the pointer once that has gone far enough with the button down. Returns whether it does.
    fn drag(&mut self, easel: &Easel) -> Result<bool> {
        let Some(press) = self.press.filter(|_| !self.covers_all) else { return Ok(false) };
        let pointer = monitors::pointer();
        let (dx, dy) = (pointer.x - press.pointer.x, pointer.y - press.pointer.y);
        let least = (THRESHOLD * self.ground.scale).round() as i32;
        if !press.is_dragged && dx.abs().max(dy.abs()) < least {
            return Ok(false);
        }
        self.press = Some(Press { pointer, is_dragged: true });
        self.move_by(easel, dx, dy)?;
        Ok(true)
    }

    // MARK: The keyboard

    /// `is_system` says that Alt is down as well, or that it is a key of the system.
    fn key(&mut self, around: &mut Around<'_>, key: VIRTUAL_KEY, is_system: bool, is_repeated: bool) -> Result<()> {
        match key {
            VK_MENU => return self.peek(true),
            VK_F4 if is_system => {
                self.deeds.push(Deed::Close);
                return Ok(());
            }
            // F10 comes this way even without Alt.
            _ if is_system && key != VK_F10 => return Ok(()),
            _ => {}
        }
        // Together with Alt, Control types letters on many keyboards.
        let is_control = is_down(VK_CONTROL) && !is_down(VK_MENU);
        let Some(command) = Command::of(key.0, is_control, is_down(VK_SHIFT)) else { return Ok(()) };
        // Whoever holds a key down for a moment too long does not want the same twice.
        if is_repeated && !matches!(command, Command::Move(..) | Command::Walk { .. }) {
            return Ok(());
        }
        self.perform(around, command)
    }

    /// Alt also works with the pointer over the picture, while another program has the keyboard. Nobody watches the
    /// keyboard for that: it is enough to look now and then.
    fn look_for_alt(&mut self) -> Result<()> {
        // Together with Control it types letters on many keyboards.
        let is_held = is_held_down(VK_MENU) && !is_held_down(VK_CONTROL);
        let has_keyboard = self.stage.has_keyboard();
        let is_meant = is_held && (self.is_tracked || self.is_peeking || has_keyboard);
        if is_meant && !self.is_peeking && !has_keyboard {
            hush_alt();
        }
        if !is_meant && !self.is_tracked {
            stop_timer(self.stage.window(), PEEK_TIMER);
        }
        self.peek(is_meant)
    }

    // MARK: The clock

    /// The monitors may have changed, and the system has not finished yet.
    pub fn wait_for_monitors(&self) {
        set_timer(self.stage.window(), MONITOR_TIMER, MONITORS);
    }

    fn ring(&mut self, around: &mut Around<'_>, timer: usize) -> Result<()> {
        let (easel, window) = (around.easel, self.stage.window());
        match timer {
            SECOND_TIMER => self.count(around),
            REST_TIMER => self.rest(easel),
            PEEK_TIMER => self.look_for_alt(),
            SWEEP_TIMER => self.sweep(),
            FOLD_TIMER => self.end_fold(easel),
            // As long as somebody holds it, it may go on any moment.
            SETTLE_TIMER if self.press.is_some_and(|press| press.is_dragged) => Ok(()),
            SETTLE_TIMER => self.settle(easel),
            SAID_TIMER => {
                stop_timer(window, SAID_TIMER);
                self.bar.confirm(easel, None)
            }
            MONITOR_TIMER => {
                stop_timer(window, MONITOR_TIMER);
                self.settle(easel)
            }
            _ => Ok(()),
        }
    }
}
