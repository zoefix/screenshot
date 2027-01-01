//! What the pointer and the keyboard do to the bar. It can be dragged anywhere, by its buttons as well.

use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VIRTUAL_KEY, VK_DOWN,
    VK_LEFT, VK_RIGHT, VK_SHIFT, VK_SPACE, VK_TAB,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, IDC_ARROW, LoadCursorW, MSG, SetCursor, SetForegroundWindow, SetWindowTextW, WM_KEYDOWN,
    WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_RBUTTONUP, WM_SYSKEYDOWN,
};
use windows::core::{HSTRING, Result};

use super::face;
use super::items::Button;
use super::window::{Bar, Stand};
use crate::canvas::Easel;
use crate::geometry::{Area, Point};
use crate::monitors;

const WM_MOUSELEAVE: u32 = 0x02A3;
/// The left button is down, among the other things that a message about the mouse tells.
const LEFT: usize = 1;
/// Somebody who moves a button so far means the whole bar.
const THRESHOLD: f32 = 5.0;

/// What is known about the pointer and the keyboard.
#[derive(Debug, Default)]
pub struct Hands {
    pub hovered: Option<Button>,
    /// The one that the keyboard presses.
    pub focused: Option<Button>,
    press: Option<Press>,
    is_tracked: bool,
    /// Where the bar can be dragged to.
    screens: Vec<Screen>,
    /// The window that had the keyboard before.
    before: Option<HWND>,
    /// What programs say right now that read the screen to people.
    said: String,
}

/// What the button of the mouse went down on, and where the pointer and the bar were on the desktop then.
#[derive(Debug, Clone, Copy)]
struct Press {
    button: Option<Button>,
    pointer: Point,
    origin: Area,
    is_dragged: bool,
}

/// A screen that the bar can be moved to.
#[derive(Debug, Clone, Copy)]
struct Screen {
    place: Area,
    work: Area,
    scale: f32,
}

/// What the user does with the bar, as far as it cannot deal with that by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deed {
    Press(Button),
    /// Wants to choose something from the menu of a button.
    Open(Button),
    /// It is somewhere else now.
    Move,
    /// A key that has nothing to do with the buttons.
    Key(VIRTUAL_KEY),
}

fn is_down(key: VIRTUAL_KEY) -> bool {
    // SAFETY: Only asks.
    unsafe { GetKeyState(key.0.into()) < 0 }
}

impl Hands {
    pub fn is_dragging(&self) -> bool {
        self.press.is_some_and(|press| press.is_dragged)
    }
}

impl Bar {
    /// `at` counts from the corner of the bar. Also says whether that is where a menu opens.
    fn button_at(&self, at: Point) -> Option<(Button, bool)> {
        self.layout.button_at(at.x as f32 / self.stand.scale, at.y as f32 / self.stand.scale)
    }

    /// The button that lights up there. As long as one is pressed that can only be the same one.
    pub(super) fn lit_at(&self, at: Point) -> Option<Button> {
        let (button, _) = self.button_at(at)?;
        self.hands.press.is_none_or(|press| press.button == Some(button)).then_some(button)
    }

    /// Returns what somebody else has to do.
    pub fn input(&mut self, easel: &Easel, message: &MSG) -> Result<Option<Deed>> {
        let position = message.lParam.0;
        let at = Point::new(i32::from(position as i16), i32::from((position >> 16) as i16));
        match message.message {
            WM_MOUSEMOVE => self.point(easel, at, message.wParam.0 & LEFT != 0),
            WM_MOUSELEAVE => {
                self.hands.is_tracked = false;
                self.hover(easel, None).map(|()| None)
            }
            // The second of two quick clicks is one like all others.
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                let button = self.button_at(at).map(|(button, _)| button);
                self.hands.press =
                    Some(Press { button, pointer: monitors::pointer(), origin: self.place, is_dragged: false });
                let screen = |monitor: monitors::Monitor| Screen {
                    place: monitor.place,
                    work: monitor.work.moved(monitor.place.left, monitor.place.top),
                    scale: monitor.scale,
                };
                self.hands.screens = monitors::all().into_iter().map(screen).collect();
                // SAFETY: The window belongs to this thread.
                unsafe { SetCapture(self.touch.window) };
                Ok(None)
            }
            WM_LBUTTONUP => self.release(easel, at),
            WM_RBUTTONUP => {
                let button = self.button_at(at).map(|(button, _)| button);
                Ok(button.filter(|button| button.has_menu()).map(Deed::Open))
            }
            WM_KEYDOWN | WM_SYSKEYDOWN => self.key(easel, VIRTUAL_KEY(message.wParam.0 as u16)),
            _ => Ok(None),
        }
    }

    fn point(&mut self, easel: &Easel, at: Point, is_pressed: bool) -> Result<Option<Deed>> {
        // SAFETY: The structure is complete, the window belongs to this thread, and the cursor to the system.
        unsafe {
            SetCursor(LoadCursorW(None, IDC_ARROW).ok());
            if !self.hands.is_tracked {
                let (size, window) = (size_of::<TRACKMOUSEEVENT>() as u32, self.touch.window);
                let mut wanted =
                    TRACKMOUSEEVENT { cbSize: size, dwFlags: TME_LEAVE, hwndTrack: window, ..Default::default() };
                let _ = TrackMouseEvent(&mut wanted);
            }
        }
        self.hands.is_tracked = true;
        // Something else may have taken the mouse away meanwhile, and nobody tells.
        if let Some(press) = self.hands.press.take_if(|_| !is_pressed)
            && press.is_dragged
        {
            self.settle(easel)?;
            return Ok(Some(Deed::Move));
        }
        if let Some(press) = self.hands.press {
            let pointer = monitors::pointer();
            let (dx, dy) = (pointer.x - press.pointer.x, pointer.y - press.pointer.y);
            let least = if press.button.is_none() { 0 } else { self.pixels(THRESHOLD) };
            if press.is_dragged || dx.abs().max(dy.abs()) > least {
                self.hands.press = Some(Press { is_dragged: true, ..press });
                let place = press.origin.moved(dx, dy);
                let screen = self.hands.screens.iter().find(|screen| screen.place.contains(pointer));
                self.put(screen.map_or(place, |screen| place.kept_within(screen.work)));
                self.hover(easel, None)?;
                return Ok(Some(Deed::Move));
            }
        }
        self.hover(easel, self.lit_at(at)).map(|()| None)
    }

    fn release(&mut self, easel: &Easel, at: Point) -> Result<Option<Deed>> {
        // SAFETY: Only gives up what was taken when the button went down.
        let _ = unsafe { ReleaseCapture() };
        let Some(press) = self.hands.press.take() else { return Ok(None) };
        if press.is_dragged {
            self.settle(easel)?;
            return Ok(Some(Deed::Move));
        }
        let found = self.button_at(at).filter(|(button, _)| Some(*button) == press.button);
        Ok(found
            .map(|(button, opens)| if opens || button.is_menu() { Deed::Open(button) } else { Deed::Press(button) }))
    }

    /// It was let go somewhere, maybe on another screen.
    fn settle(&mut self, easel: &Easel) -> Result<()> {
        let middle = self.place.origin().moved(self.place.width() / 2, self.place.height() / 2);
        let screen = self.hands.screens.iter().find(|screen| screen.place.contains(middle)).copied();
        self.hands.screens.clear();
        if let Some(Screen { work, scale, .. }) = screen {
            self.stand_on(easel, Stand { work, scale, ..self.stand })?;
        }
        self.put(self.place.kept_within(self.stand.work));
        Ok(())
    }

    fn hover(&mut self, easel: &Easel, button: Option<Button>) -> Result<()> {
        if self.hands.hovered == button {
            return Ok(());
        }
        self.hands.hovered = button;
        self.draw(easel)?;
        self.explain(easel)
    }

    // MARK: The keyboard

    /// So that the keys work. Whoever had the keyboard before gets it back in the end. Returns false if that was the
    /// bar.
    pub fn take_keyboard(&mut self) -> bool {
        // SAFETY: The window belongs to this thread.
        unsafe {
            let front = GetForegroundWindow();
            if front == self.touch.window {
                return false;
            }
            self.hands.before = Some(front).filter(|window| !window.is_invalid());
            let _ = SetForegroundWindow(self.touch.window);
            true
        }
    }

    /// To whoever had it before, unless somebody has taken it by now.
    pub fn give_keyboard_back(&mut self, easel: &Easel) -> Result<()> {
        // SAFETY: A window that is gone by now is an error and nothing else.
        unsafe {
            if let Some(before) = self.hands.before.take().filter(|_| GetForegroundWindow() == self.touch.window) {
                let _ = SetForegroundWindow(before);
            }
        }
        self.focus(easel, None)
    }

    /// The button that Space presses from now on.
    fn focus(&mut self, easel: &Easel, button: Option<Button>) -> Result<()> {
        if self.hands.focused == button {
            return Ok(());
        }
        self.hands.focused = button;
        self.announce();
        self.draw(easel)?;
        self.explain(easel)
    }

    /// Programs that read the screen to people have no other way to get to know which button it is, and whether it is
    /// on.
    pub(super) fn announce(&mut self) {
        let knob = self.hands.focused.and_then(|button| self.layout.find(button)).map(|(knob, _)| knob);
        let said = knob.map_or_else(|| self.title.to_owned(), |knob| face::spoken(&knob, &self.hot_key));
        if said != self.hands.said {
            // SAFETY: The window belongs to this thread, and the text lives until the call returns.
            let _ = unsafe { SetWindowTextW(self.touch.window, &HSTRING::from(&said)) };
            self.hands.said = said;
        }
    }

    fn key(&mut self, easel: &Easel, key: VIRTUAL_KEY) -> Result<Option<Deed>> {
        let is_forward = match key {
            VK_TAB => !is_down(VK_SHIFT),
            VK_RIGHT => true,
            VK_LEFT => false,
            VK_SPACE => {
                let deed = |button: Button| if button.is_menu() { Deed::Open(button) } else { Deed::Press(button) };
                return Ok(self.hands.focused.map(deed));
            }
            VK_DOWN => return Ok(self.hands.focused.filter(|button| button.has_menu()).map(Deed::Open)),
            _ => return Ok(Some(Deed::Key(key))),
        };
        let next = self.layout.next(self.hands.focused, is_forward);
        self.focus(easel, next).map(|()| None)
    }
}
