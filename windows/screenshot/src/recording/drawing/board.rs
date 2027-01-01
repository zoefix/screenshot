//! Where somebody draws on the live screen: a window with the marks, which every click goes through, and another one
//! that takes the pointer and the keyboard as long as somebody draws.

use std::fmt;
use std::time::Instant;

use screenshot_marks::Command;
use screenshot_model::{MarkArea, MarkPoint};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::Input::Ime::{HIMC, ImmAssociateContext};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, ReleaseCapture, SetCapture, VIRTUAL_KEY, VK_BACK, VK_CONTROL, VK_DELETE, VK_DOWN, VK_ESCAPE, VK_LEFT,
    VK_MENU, VK_RIGHT, VK_SHIFT, VK_SPACE, VK_TAB, VK_UP,
};
use windows::Win32::UI::WindowsAndMessaging::{
    IDC_CROSS, KillTimer, LoadCursorW, MSG, SetCursor, SetTimer, WM_KEYDOWN, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN,
    WM_LBUTTONUP, WM_MOUSEMOVE, WM_TIMER,
};
use windows::core::Result;

use super::access::WORDS_TIMER;
use super::ink::Ink;
use super::sketch::{Key, Sketch, Wish};
use super::tools::Choice;
use crate::access::asked;
use crate::canvas::Easel;
use crate::floating::{Floating, Touch};
use crate::geometry::Area;
use crate::keyboard;
use crate::recording::bar::{Button, Palette};
use crate::texts;

const TIMER: usize = 1;
/// How often to look whether a mark has to go, in milliseconds.
const LOOK: u32 = 100;

pub struct Board {
    pub(super) sketch: Sketch,
    /// What is recorded, on the desktop.
    pub(super) area: Area,
    pub(super) scale: f32,
    is_calm: bool,
    /// Marks go away by themselves.
    is_fading: bool,
    begun: Instant,
    /// There as long as somebody draws. Takes the pointer and the keyboard.
    pub(super) hand: Option<Floating>,
    /// There as long as somebody draws, or there is anything to see.
    ink: Option<Ink>,
}

impl fmt::Debug for Board {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Board").field("area", &self.area).finish_non_exhaustive()
    }
}

fn is_down(key: VIRTUAL_KEY) -> bool {
    // SAFETY: Only asks.
    unsafe { GetKeyState(key.0.into()) < 0 }
}

impl Board {
    /// `area` is what is recorded, on the desktop.
    pub fn new(area: Area, scale: f32, is_fading: bool, is_calm: bool) -> Self {
        let (sketch, begun) = (Sketch::new(), Instant::now());
        Self { sketch, area, scale, is_calm, is_fading, begun, hand: None, ink: None }
    }

    pub fn owns(&self, window: HWND) -> bool {
        self.hand.as_ref().is_some_and(|hand| hand.window == window)
            || self.ink.as_ref().is_some_and(|ink| ink.window() == window)
    }

    pub fn is_drawing(&self) -> bool {
        self.hand.is_some()
    }

    pub fn has_keyboard(&self) -> bool {
        self.hand.as_ref().is_some_and(Floating::has_keyboard)
    }

    pub fn palette(&self) -> Palette {
        self.sketch.palette(self.is_fading)
    }

    /// From now on the pointer draws, and so does the keyboard.
    pub fn start(&mut self, easel: &Easel) -> Result<()> {
        if self.is_drawing() {
            return Ok(());
        }
        if self.ink.is_none() {
            self.ink = Some(Ink::new(easel, self.area, self.scale, self.is_calm)?);
        }
        let hand = Floating::new(easel, texts::RECORD_DRAW.get(), self.area, Touch::Takes, false)?;
        hand.show();
        // SAFETY: The window belongs to this thread. Letters are commands here, so no input method may keep them.
        unsafe { ImmAssociateContext(hand.window, HIMC::default()) };
        keyboard::borrow(hand.window);
        self.hand = Some(hand);
        Ok(())
    }

    /// The marks stay until somebody clears them, and clicks reach what is below them again.
    pub fn stop(&mut self, easel: &Easel) -> Result<()> {
        let Some(hand) = self.hand.take() else { return Ok(()) };
        self.sketch.stop();
        // Nothing happens if the bar has it again.
        keyboard::give_back(hand.window);
        drop(hand);
        self.refresh(easel)
    }

    /// The movie is over, and nobody needs the marks any more.
    pub fn leave(&mut self) {
        (self.hand, self.ink) = (None, None);
    }

    /// The user wants marks to go away by themselves, or not any more.
    pub fn follow(&mut self, easel: &Easel, is_fading: bool) -> Result<()> {
        if self.is_fading == is_fading {
            return Ok(());
        }
        self.is_fading = is_fading;
        self.tell_fading(is_fading);
        self.refresh(easel)
    }

    /// One of the tools that are next to the bar.
    pub fn press(&mut self, easel: &Easel, button: Button) -> Result<Option<Wish>> {
        match button {
            Button::Tool(tool) => self.sketch.choose(Choice::Tool(tool)),
            Button::Color(color) => self.sketch.choose(Choice::Color(color)),
            Button::TakeBack => self.sketch.take_back(),
            Button::Clear => self.sketch.clear(),
            Button::Fading => return Ok(Some(Wish::Fade)),
            Button::EndDrawing => return Ok(Some(Wish::Stop)),
            _ => {}
        }
        // The next key belongs to the board again.
        if let Some(hand) = &self.hand {
            keyboard::borrow(hand.window);
        }
        self.refresh(easel).map(|()| None)
    }

    // MARK: Input

    fn point(&self, message: &MSG) -> MarkPoint {
        let position = message.lParam.0;
        let along = |units: isize| f64::from(units as i16) / f64::from(self.scale);
        MarkPoint { x: along(position), y: along(position >> 16) }
    }

    /// Returns what somebody else has to do.
    pub fn input(&mut self, easel: &Easel, message: &MSG) -> Result<Option<Wish>> {
        if let Some(asked) = asked(message) {
            self.answer(asked);
            return self.refresh(easel).map(|()| None);
        }
        match message.message {
            WM_TIMER if message.wParam.0 == WORDS_TIMER => self.tell_place(),
            WM_TIMER => {
                let has_changed = self.sketch.tick(self.begun.elapsed().as_secs_f64());
                if let Some(ink) = &mut self.ink {
                    ink.tick();
                }
                if has_changed {
                    self.refresh(easel)?;
                } else {
                    self.look_at_clock();
                }
            }
            WM_MOUSEMOVE => {
                // SAFETY: The cursor belongs to the system.
                unsafe { SetCursor(LoadCursorW(None, IDC_CROSS).ok()) };
                if self.sketch.drag(self.point(message), is_down(VK_SHIFT), is_down(VK_MENU)) {
                    self.paint(easel)?;
                }
            }
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                // SAFETY: The window belongs to this thread.
                unsafe { SetCapture(message.hwnd) };
                self.sketch.press(self.point(message));
                self.paint(easel)?;
            }
            WM_LBUTTONUP => {
                // SAFETY: Only gives up what was taken when the button went down.
                let _ = unsafe { ReleaseCapture() };
                self.sketch.release();
                self.refresh(easel)?;
            }
            WM_KEYDOWN => {
                let key = self.key(VIRTUAL_KEY(message.wParam.0 as u16), message.lParam.0 & (1 << 30) != 0);
                let (width, height) = (self.area.width(), self.area.height());
                let [width, height] = [width, height].map(|side| f64::from(side) / f64::from(self.scale));
                let room = MarkArea { x: 0.0, y: 0.0, width, height };
                let Some(key) = key else { return Ok(None) };
                let before = self.state_before(key);
                let wish = self.sketch.press_key(key, room);
                self.tell_key(key, before);
                self.refresh(easel)?;
                return Ok(wish);
            }
            _ => {}
        }
        Ok(None)
    }

    /// What a key means here. One that is held down repeats itself only where that makes sense.
    fn key(&self, key: VIRTUAL_KEY, is_repeated: bool) -> Option<Key> {
        let (is_control, is_shift) = (is_down(VK_CONTROL), is_down(VK_SHIFT));
        let step = if is_shift { 10.0 } else { 1.0 } / f64::from(self.scale);
        let go = |dx: f64, dy: f64| {
            let (dx, dy) = (dx * step, dy * step);
            Key::Arrange(if is_control { Command::Resize { dx, dy } } else { Command::Move { dx, dy } })
        };
        Some(match key {
            VK_LEFT => go(-1.0, 0.0),
            VK_RIGHT => go(1.0, 0.0),
            VK_UP => go(0.0, -1.0),
            VK_DOWN => go(0.0, 1.0),
            VIRTUAL_KEY(0x5A) if is_control => Key::TakeBack,
            _ if is_repeated || (is_control && key != VK_CONTROL) => return None,
            VK_TAB => Key::Arrange(Command::Walk { is_forward: !is_shift }),
            VK_SPACE => Key::Arrange(Command::Place),
            VK_DELETE | VK_BACK => Key::Arrange(Command::Delete),
            VK_ESCAPE => Key::Back,
            VIRTUAL_KEY(number @ (0x30..=0x39 | 0x41..=0x5A)) => {
                Key::Letter(char::from(number as u8).to_ascii_lowercase())
            }
            _ => return None,
        })
    }

    // MARK: What can be seen

    fn paint(&mut self, easel: &Easel) -> Result<()> {
        self.ink.as_mut().map_or(Ok(()), |ink| ink.show(easel, self.sketch.document()))
    }

    /// Something may have changed that has nothing to do with the stroke of the moment.
    fn refresh(&mut self, easel: &Easel) -> Result<()> {
        self.sketch.plan(self.is_fading, self.begun.elapsed().as_secs_f64());
        self.paint(easel)?;
        self.look_at_clock();
        Ok(())
    }

    /// Keeps the timer going as long as there is something to wait for, and lets go of a window with nothing on it.
    fn look_at_clock(&mut self) {
        let Some(ink) = &self.ink else { return };
        // SAFETY: A timer of a window of this thread.
        unsafe {
            if self.sketch.is_waiting() || ink.is_leaving() {
                SetTimer(Some(ink.window()), TIMER, LOOK, None);
                return;
            }
            let _ = KillTimer(Some(ink.window()), TIMER);
        }
        if !self.is_drawing() && self.sketch.document().is_empty() {
            self.ink = None;
        }
    }
}
