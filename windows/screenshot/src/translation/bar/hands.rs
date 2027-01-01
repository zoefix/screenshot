//! What the pointer does to the bar. It can be dragged anywhere, by its buttons as well. Everything on it has a key that
//! works on the picture, so the bar never takes the keyboard.

use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent,
};
use windows::Win32::UI::WindowsAndMessaging::{
    IDC_ARROW, LoadCursorW, MSG, SetCursor, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
};
use windows::core::Result;

use super::layout::{Button, Part};
use super::window::Bar;
use crate::access::asked;
use crate::canvas::Easel;
use crate::geometry::{Area, Point};
use crate::monitors;

const WM_MOUSELEAVE: u32 = 0x02A3;
/// The left button is down, among the other things that a message about the mouse tells.
const LEFT: usize = 1;
/// Somebody who moves a button so far means the whole bar.
const THRESHOLD: f32 = 5.0;

#[derive(Debug, Default)]
pub struct Hands {
    pub hovered: Option<Part>,
    press: Option<Press>,
    is_tracked: bool,
}

/// What the button of the mouse went down on, and where the pointer and the bar were on the desktop then.
#[derive(Debug, Clone, Copy)]
struct Press {
    part: Option<Part>,
    pointer: Point,
    place: Area,
    is_dragged: bool,
}

impl Hands {
    pub fn is_dragging(&self) -> bool {
        self.press.is_some_and(|press| press.is_dragged)
    }
}

impl Bar {
    /// Returns the button that somebody has pressed.
    pub fn input(&mut self, easel: &Easel, message: &MSG) -> Result<Option<Button>> {
        if let Some(asked) = asked(message) {
            return Ok(self.pressed(asked));
        }
        let position = message.lParam.0;
        let at = Point::new(i32::from(position as i16), i32::from((position >> 16) as i16));
        match message.message {
            WM_MOUSEMOVE => self.point(easel, at, message.wParam.0 & LEFT != 0).map(|()| None),
            WM_MOUSELEAVE => {
                self.hands.is_tracked = false;
                self.hover(easel, None).map(|()| None)
            }
            // The second of two quick clicks is one like all others.
            WM_LBUTTONDOWN | WM_LBUTTONDBLCLK => {
                let (pointer, place) = (monitors::pointer(), self.place());
                self.hands.press = Some(Press { part: self.part_at(at), pointer, place, is_dragged: false });
                // SAFETY: The window belongs to this thread.
                unsafe { SetCapture(self.touch.window) };
                Ok(None)
            }
            WM_LBUTTONUP => {
                // SAFETY: Only gives up what was taken when the button went down.
                let _ = unsafe { ReleaseCapture() };
                let Some(press) = self.hands.press.take() else { return Ok(None) };
                if press.is_dragged {
                    self.hover(easel, self.part_at(at))?;
                    return self.explain(easel).map(|()| None);
                }
                let part = self.part_at(at).filter(|part| Some(*part) == press.part);
                let button = if let Some(Part::Button(button)) = part { Some(button) } else { None };
                Ok(button.filter(|button| self.state.can_use(*button)))
            }
            _ => Ok(None),
        }
    }

    fn point(&mut self, easel: &Easel, at: Point, is_pressed: bool) -> Result<()> {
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
        self.hands.press.take_if(|_| !is_pressed);
        let Some(press) = self.hands.press else { return self.hover(easel, self.part_at(at)) };
        let pointer = monitors::pointer();
        let (dx, dy) = (pointer.x - press.pointer.x, pointer.y - press.pointer.y);
        let is_on_button = matches!(press.part, Some(Part::Button(_)));
        let least = if is_on_button { self.pixels(THRESHOLD) } else { 0 };
        if press.is_dragged || dx.abs().max(dy.abs()) > least {
            self.hands.press = Some(Press { is_dragged: true, ..press });
            self.is_by_hand = true;
            self.hover(easel, None)?;
            self.hush()?;
            return self.put(press.place.moved(dx, dy).kept_within(self.stand.limits));
        }
        // As long as something is pressed nothing else lights up.
        self.hover(easel, self.part_at(at).filter(|part| Some(*part) == press.part))
    }

    fn hover(&mut self, easel: &Easel, part: Option<Part>) -> Result<()> {
        if self.hands.hovered == part {
            return Ok(());
        }
        self.hands.hovered = part;
        self.draw(easel)?;
        self.explain(easel)
    }
}
