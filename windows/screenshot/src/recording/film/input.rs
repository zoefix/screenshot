//! What comes from the mouse, the keyboard and the clock to the windows of a recording.

use windows::Win32::UI::Input::KeyboardAndMouse::{VIRTUAL_KEY, VK_ESCAPE, VK_RETURN, VK_SPACE};
use windows::Win32::UI::WindowsAndMessaging::{KillTimer, MSG, WM_HOTKEY, WM_TIMER};
use windows::core::Result;

use super::course::{ESCAPE, HELD};
use super::{COUNT_TIMER, Film, LEAVE_TIMER, PATIENCE_TIMER};
use crate::canvas::Easel;
use crate::recording::bar::{self, Button, Deed};
use crate::recording::drawing::Wish as Drawn;
use crate::recording::state::Phase;

/// What the user wants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wish {
    Press(Button),
    /// To choose something from the menu of a button.
    Open(Button),
    /// Marks should go away by themselves, or not any more.
    Fade,
    /// A second of the countdown has gone by.
    Tick,
    /// The movie should begin right now.
    Skip,
    /// The other program does not do what it was asked for.
    LoseHope,
}

impl Film {
    pub fn input(&mut self, easel: &Easel, message: &MSG) -> Result<Option<Wish>> {
        if self.companions.owns(message.hwnd) {
            return self.companions.input(easel, message).map(|()| None);
        }
        if self.board.owns(message.hwnd) {
            let drawn = self.board.input(easel, message)?;
            return self.drawn(easel, drawn);
        }
        if let Some(tools) = self.tools.as_mut().filter(|tools| tools.owns(message.hwnd)) {
            let Some(Deed::Press(button)) = tools.input(easel, message)? else { return Ok(None) };
            let drawn = self.board.press(easel, button)?;
            return self.drawn(easel, drawn);
        }
        match (message.message, message.wParam.0) {
            (WM_TIMER, COUNT_TIMER) => return Ok(Some(Wish::Tick)),
            (WM_TIMER, timer) => {
                // SAFETY: A timer of a window of this thread. The others ring only once.
                let _ = unsafe { KillTimer(Some(message.hwnd), timer) };
                if timer == LEAVE_TIMER {
                    self.companions.leave();
                    self.board.leave();
                }
                return Ok((timer == PATIENCE_TIMER).then_some(Wish::LoseHope));
            }
            (WM_HOTKEY, number) if number == ESCAPE as usize => return Ok(Some(Wish::Press(Button::Wait))),
            (WM_HOTKEY, _) => {
                // Return has begun the countdown, and may still be held down.
                let is_meant = self.countdown.as_ref().is_some_and(|(_, begun)| begun.elapsed() > HELD);
                return Ok(is_meant.then_some(Wish::Skip));
            }
            _ => {}
        }
        Ok(match self.bar.input(easel, message)? {
            Some(Deed::Press(button)) => Some(Wish::Press(button)),
            Some(Deed::Open(button)) => Some(Wish::Open(button)),
            Some(Deed::Key(key)) => return self.key(easel, key),
            Some(Deed::Move) => {
                self.is_moved = true;
                if let Some(tools) = &mut self.tools {
                    tools.follow(easel, &self.bar)?;
                }
                None
            }
            None => None,
        })
    }

    /// The tools show what has become of it.
    fn drawn(&mut self, easel: &Easel, drawn: Option<Drawn>) -> Result<Option<Wish>> {
        if let Some(tools) = &mut self.tools {
            tools.show(easel, bar::tools(self.board.palette()))?;
        }
        Ok(drawn.map(|drawn| match drawn {
            Drawn::Stop => Wish::Press(Button::Draw),
            Drawn::Fade => Wish::Fade,
        }))
    }

    /// Return goes on with whatever comes next, and Escape goes back.
    fn key(&mut self, easel: &Easel, key: VIRTUAL_KEY) -> Result<Option<Wish>> {
        const DRAW: VIRTUAL_KEY = VIRTUAL_KEY(0x44);
        let button = match (self.state.phase(), key) {
            (Phase::Ready, VK_RETURN) => Button::Start,
            (Phase::Ready, VK_ESCAPE) => Button::Close,
            (Phase::Counting(_), VK_ESCAPE) => Button::Wait,
            (Phase::Counting(_), VK_RETURN | VK_SPACE) => return Ok(Some(Wish::Skip)),
            (Phase::Running | Phase::Paused, VK_RETURN) => Button::Stop,
            // A movie does not end because somebody presses a key that usually means nothing.
            (Phase::Running | Phase::Paused, VK_ESCAPE) => {
                self.bar.give_keyboard_back(easel)?;
                return Ok(None);
            }
            (Phase::Ready | Phase::Running | Phase::Paused, DRAW) => Button::Draw,
            _ => return Ok(None),
        };
        Ok(Some(Wish::Press(button)))
    }

    /// From now on the keys do something with the bar. Returns false if they have done so before.
    pub fn take_keyboard(&self) -> bool {
        self.bar.take_keyboard()
    }

    pub fn give_keyboard_back(&mut self, easel: &Easel) -> Result<()> {
        self.bar.give_keyboard_back(easel)
    }
}
