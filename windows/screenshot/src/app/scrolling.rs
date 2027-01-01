//! From an area to a long image of what scrolls through it.

use windows::Win32::UI::WindowsAndMessaging::MSG;
use windows::core::Result;

use super::App;
use crate::geometry::Area;

impl App {
    /// The selection is over, and everything on the screen moves again. `area` is in the pixels of the monitor.
    pub(super) fn begin_scrolling(&mut self, monitor: usize, area: Area) -> Result<()> {
        let _ = (monitor, area);
        Ok(())
    }

    pub(super) fn roll_input(&mut self, message: &MSG) -> Result<()> {
        let _ = message;
        Ok(())
    }
}
