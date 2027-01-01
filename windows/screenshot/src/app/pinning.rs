//! Pinned images: where they come from, and what can be done with them.

use screenshot_output::Shot;
use windows::Win32::UI::WindowsAndMessaging::MSG;
use windows::core::Result;

use super::App;
use crate::geometry::Area;

/// An image that is going to stay in front of everything.
#[derive(Debug, Clone)]
pub struct Pinned {
    /// As it was selected, with all marks in it, but without the look.
    pub shot: Shot,
    /// Where it was on the desktop.
    pub origin: Area,
    pub monitor: usize,
    /// The one in the history.
    pub capture: Option<String>,
}

impl App {
    pub(super) fn pin(&mut self, image: Pinned) -> Result<()> {
        let _ = image;
        Ok(())
    }

    pub(super) fn pin_input(&mut self, message: &MSG) -> Result<()> {
        let _ = message;
        Ok(())
    }

    /// Hides all of them for a while, or brings them back.
    pub(super) fn show_pins(&mut self, is_shown: bool) -> Result<()> {
        let _ = is_shown;
        Ok(())
    }

    pub(super) fn close_pins(&mut self) -> Result<()> {
        self.pins.clear();
        Ok(())
    }
}
