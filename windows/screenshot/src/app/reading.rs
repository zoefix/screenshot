//! From an area to its text.

use screenshot_output::Shot;
use windows::Win32::UI::WindowsAndMessaging::MSG;
use windows::core::Result;

use super::App;
use crate::geometry::Area;

impl App {
    /// Reads an image, copies what is written in it, and shows the card with the text next to where it was.
    pub(super) fn read(&mut self, shot: Shot, origin: Area, monitor: usize) -> Result<()> {
        let _ = (shot, origin, monitor);
        Ok(())
    }

    pub(super) fn desk_input(&mut self, message: &MSG) -> Result<()> {
        let _ = message;
        Ok(())
    }
}
