//! What the pointer and the keyboard do to the card.

use windows::Win32::UI::Input::KeyboardAndMouse::{
    ReleaseCapture, SetCapture, TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent, VIRTUAL_KEY, VK_C, VK_CONTROL, VK_ESCAPE,
    VK_MENU, VK_RETURN, VK_SHIFT, VK_SPACE, VK_TAB, VK_W,
};
use windows::Win32::UI::WindowsAndMessaging::{
    MSG, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_RBUTTONUP, WM_TIMER,
};
use windows::core::Result;

use super::layout::{Button, Stop, Text};
use super::window::{BlockCard, LOOK_TIMER, LOOKS};
use crate::access::asked;
use crate::canvas::Easel;
use crate::geometry::{Area, Point};
use crate::keyboard::{asks_for_menu, is_down};
use crate::reading::{TYPED, ask_about};
use crate::texts;
use crate::translation::command::Command;

const WM_MOUSELEAVE: u32 = 0x02A3;

/// What the user wants, as far as the card cannot do it by itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Deed {
    Copy(String),
    /// These words belong into the picture.
    Write(String),
    /// The picture shows the original of the block, or its translation again.
    Restore(bool),
    /// A word for the glossary, and what it means. `BlockCard::learned` wants to know what became of it.
    Learn(String, String),
    /// Something about the whole picture.
    Command(Command),
    Close,
}

/// What the button of the mouse went down on.
#[derive(Debug, Clone, Copy)]
pub enum Press {
    Button(Button),
    /// The card moves along. Where the pointer and the card were on the desktop.
    Ground(Point, Area),
}

impl BlockCard {
    pub fn input(&mut self, easel: &Easel, message: &MSG) -> Result<Option<Deed>> {
        let position = message.lParam.0;
        let at = Point::new(i32::from(position as i16), i32::from((position >> 16) as i16));
        let on_desktop = Point::new(message.pt.x, message.pt.y);
        let text = self.text_of(message.hwnd);
        if let Some(asked) = asked(message) {
            return self.answer(easel, asked);
        }
        if let Some(text) = text.filter(|_| asks_for_menu(message)) {
            let text_box = self.text_box(text);
            return Ok(ask_about(self.frame.window, text_box, Some(text_box.corner())).map(Deed::Copy));
        }
        if message.message == WM_KEYDOWN {
            return self.key(easel, VIRTUAL_KEY(message.wParam.0 as u16), text);
        }
        if let Some(text) = text {
            return match message.message {
                WM_LBUTTONDOWN => self.focus(easel, None).map(|()| None),
                WM_RBUTTONUP => Ok(ask_about(self.frame.window, self.text_box(text), None).map(Deed::Copy)),
                // Everything else is between the system and its control.
                _ => Ok(None),
            };
        }
        match message.message {
            TYPED => self.arrange(easel, false)?,
            WM_TIMER if message.wParam.0 == LOOK_TIMER => self.look(easel)?,
            WM_MOUSEMOVE => self.point(easel, at, on_desktop)?,
            WM_MOUSELEAVE => self.hover(easel, None)?,
            WM_LBUTTONDOWN => {
                let ground = Press::Ground(on_desktop, self.place);
                self.pressed = Some(self.button_at(at).map_or(ground, Press::Button));
                // SAFETY: The window belongs to this thread.
                unsafe { SetCapture(self.frame.window) };
            }
            WM_LBUTTONUP => {
                // SAFETY: Only gives up what was taken above.
                let _ = unsafe { ReleaseCapture() };
                if let Some(Press::Button(button)) = self.pressed.take()
                    && self.button_at(at) == Some(button)
                {
                    return self.press(easel, button);
                }
            }
            _ => {}
        }
        Ok(None)
    }

    fn button_at(&self, at: Point) -> Option<Button> {
        self.layout.button_at(at.x as f32 / self.scale, at.y as f32 / self.scale)
    }

    /// `on_desktop` is the same place, which does not move along with the card.
    fn point(&mut self, easel: &Easel, at: Point, on_desktop: Point) -> Result<()> {
        if let Some(Press::Ground(pointer, place)) = self.pressed {
            self.place = place.moved(on_desktop.x - pointer.x, on_desktop.y - pointer.y);
            self.frame.move_to(self.place);
            return Ok(());
        }
        let (size, window) = (size_of::<TRACKMOUSEEVENT>() as u32, self.frame.window);
        let mut wanted = TRACKMOUSEEVENT { cbSize: size, dwFlags: TME_LEAVE, hwndTrack: window, ..Default::default() };
        // SAFETY: The structure is complete, and the window belongs to this thread.
        let _ = unsafe { TrackMouseEvent(&mut wanted) };
        self.hover(easel, self.button_at(at))
    }

    fn hover(&mut self, easel: &Easel, button: Option<Button>) -> Result<()> {
        if self.hovered == button {
            return Ok(());
        }
        self.hovered = button;
        self.draw(easel)
    }

    pub(super) fn focus(&mut self, easel: &Easel, button: Option<Button>) -> Result<()> {
        if self.focused == button {
            return Ok(());
        }
        self.focused = button;
        self.draw(easel)
    }

    pub(super) fn press(&mut self, easel: &Easel, button: Button) -> Result<Option<Deed>> {
        if !self.can_use(button) {
            return Ok(None);
        }
        let copied = match button {
            Button::CopyOriginal => self.contents.original.clone(),
            Button::CopyTranslation => self.translation.text(),
            Button::Restore => return Ok(Some(Deed::Restore(!self.contents.is_restored))),
            Button::Glossary => return self.toggle_glossary(easel).map(|()| None),
            Button::Write => return self.write(easel),
            Button::Add => {
                let (word, meaning) = self.entry();
                return Ok(Some(Deed::Learn(word, meaning)));
            }
        };
        self.said = Some((button, LOOKS));
        self.frame.announce(texts::COPIED.get());
        self.draw(easel)?;
        Ok(Some(Deed::Copy(copied)))
    }

    fn write(&mut self, easel: &Easel) -> Result<Option<Deed>> {
        if self.is_writing() {
            return Ok(None);
        }
        // Whoever is content with what is there is done.
        let Some(text) = self.changed_text() else { return Ok(Some(Deed::Close)) };
        self.set_writing(easel, true)?;
        Ok(Some(Deed::Write(text)))
    }

    fn key(&mut self, easel: &Easel, key: VIRTUAL_KEY, text: Option<Text>) -> Result<Option<Deed>> {
        // Together with Alt, Control types letters on many keyboards.
        let (is_control, is_shift) = (is_down(VK_CONTROL) && !is_down(VK_MENU), is_down(VK_SHIFT));
        let has_selection = text.is_some_and(|text| self.text_box(text).has_selection());
        match key {
            VK_ESCAPE => return Ok(Some(Deed::Close)),
            VK_W if is_control => return Ok(Some(Deed::Close)),
            // The control copies what is selected.
            VK_C if is_control && !is_shift && has_selection => {}
            VK_TAB if !is_control => self.walk(easel, text, !is_shift)?,
            VK_RETURN if !is_control && !is_shift && text.is_some() => {
                return match text {
                    Some(Text::Translation) => self.write(easel),
                    Some(Text::Word | Text::Meaning) => self.press(easel, Button::Add),
                    _ => Ok(None),
                };
            }
            VK_RETURN | VK_SPACE if text.is_none() => {
                if let Some(button) = self.focused {
                    return self.press(easel, button);
                }
            }
            _ if is_control => return Ok(Command::of(key.0, true, is_shift).map(Deed::Command)),
            _ => {}
        }
        Ok(None)
    }

    fn walk(&mut self, easel: &Easel, text: Option<Text>, is_forward: bool) -> Result<()> {
        let from = text.map(Stop::Text).or(self.focused.map(Stop::Button));
        let next = self.layout.next(from, is_forward, |button| self.can_use(button));
        match next {
            Stop::Text(text) => {
                self.text_box(text).focus();
                self.focus(easel, None)
            }
            Stop::Button(button) => {
                self.frame.focus();
                self.focus(easel, Some(button))
            }
        }
    }

    /// Time has gone by.
    fn look(&mut self, easel: &Easel) -> Result<()> {
        let Some((button, left)) = self.said else { return Ok(()) };
        self.said = (left > 1).then_some((button, left - 1));
        if self.said.is_none() { self.draw(easel) } else { Ok(()) }
    }
}
