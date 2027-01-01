//! Everything about a selection without a mouse. Tab goes from the area to the annotations on it, then to what can be
//! chosen about them and to the tools, and back to the area.

use screenshot_marks::Command;
use screenshot_model::MarkTool;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    VIRTUAL_KEY, VK_DOWN, VK_ESCAPE, VK_LEFT, VK_RIGHT, VK_SPACE, VK_UP,
};
use windows::core::Result;

use super::App;
use super::drawing::{NO_ROOM, both};
use crate::overlay::{Button, Stop};

impl App {
    pub(super) fn walk(&mut self, index: usize, is_forward: bool) -> Result<()> {
        let has_mark = self.has_chosen_mark();
        if self.slots[index].curtain.stop().is_some() {
            if self.slots[index].curtain.walk(&self.easel, is_forward)? {
                return Ok(());
            }
            self.put_keyboard_on(index, None)?;
            // The annotation that these options belong to is still selected.
            if !is_forward && (has_mark || self.walk_marks(false)?) {
                return Ok(());
            }
        } else if is_forward || has_mark {
            if self.walk_marks(is_forward)? || is_forward && self.slots[index].curtain.walk(&self.easel, true)? {
                return Ok(());
            }
        } else if self.slots[index].curtain.walk(&self.easel, false)? {
            return Ok(());
        }
        self.choose_no_mark(index)
    }

    /// The arrows go from button to button, and Escape goes back to the area. Returns false when the key means the same
    /// as everywhere.
    pub(super) fn press_in_bars(&mut self, index: usize, key: VIRTUAL_KEY, is_repeat: bool) -> Result<bool> {
        let Some(stop) = self.slots[index].curtain.stop() else { return Ok(false) };
        match key {
            VK_ESCAPE => self.put_keyboard_on(index, None)?,
            VK_LEFT | VK_UP => self.slots[index].curtain.step(&self.easel, false)?,
            VK_RIGHT | VK_DOWN => self.slots[index].curtain.step(&self.easel, true)?,
            VK_SPACE if is_repeat => {}
            VK_SPACE => self.press_stop(index, stop)?,
            _ => return Ok(false),
        }
        Ok(true)
    }

    fn press_stop(&mut self, index: usize, stop: Stop) -> Result<()> {
        match stop {
            Stop::Choice(choice) => {
                let pick = self.slots[index].curtain.pick(choice);
                pick.map_or(Ok(()), |pick| self.pick(pick))
            }
            // From now on the arrows move the pointer to the color.
            Stop::Button(Button::Color) => {
                self.put_keyboard_on(index, None)?;
                self.push(Button::Color)
            }
            Stop::Button(button) => self.push(button),
        }
    }

    pub(super) fn put_keyboard_on(&mut self, index: usize, stop: Option<Stop>) -> Result<()> {
        self.slots[index].curtain.put_keyboard_on(&self.easel, stop)
    }

    // MARK: Annotations

    fn has_chosen_mark(&self) -> bool {
        let drawing = self.visit.as_ref().and_then(|visit| visit.drawing.as_ref());
        drawing.is_some_and(|drawing| drawing.controller.document.selection().is_some())
    }

    /// Returns false behind the last one, and when there is none.
    fn walk_marks(&mut self, is_forward: bool) -> Result<bool> {
        let Some((drawing, marks)) = both(self) else { return Ok(false) };
        let effect = drawing.controller.perform(Command::Walk { is_forward }, NO_ROOM, marks);
        let Some(effect) = effect else { return Ok(false) };
        self.act(effect)?;
        Ok(true)
    }

    /// The keys belong to the area again.
    pub(super) fn choose_no_mark(&mut self, index: usize) -> Result<()> {
        self.put_keyboard_on(index, None)?;
        if let Some((drawing, _)) = both(self) {
            drawing.controller.document.select(None);
        }
        self.refresh(index, None)
    }

    /// The same as a click on it. Once more opens a text.
    pub(super) fn choose_mark(&mut self, index: usize, id: u64, is_press: bool) -> Result<()> {
        self.end_typing()?;
        self.put_keyboard_on(index, None)?;
        let Some((drawing, marks)) = both(self) else { return Ok(()) };
        let chosen = drawing.controller.document.selection().filter(|chosen| chosen.id == id);
        if is_press && chosen.is_some_and(|chosen| chosen.tool == MarkTool::Text) {
            let effect = drawing.controller.perform(Command::Place, NO_ROOM, marks);
            return effect.map_or(Ok(()), |effect| self.act(effect));
        }
        drawing.controller.document.select(Some(id));
        self.refresh(index, None)
    }
}
