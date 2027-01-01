//! What the history has to do with everything else.

use screenshot_settings::CaptureAction;
use windows::core::Result;

use super::App;
use crate::commands::Command;

impl App {
    /// Does something with captures that were chosen in the history or in the editor. `ToStudio::Used` is the answer.
    pub(super) fn use_captures(&mut self, captures: Vec<String>, action: CaptureAction) -> Result<()> {
        let _ = (captures, action);
        Ok(())
    }

    /// Opens one of the last captures in the editor. 0 is the newest.
    pub(super) fn edit_recent(&mut self, index: usize) -> Result<()> {
        let _ = index;
        Ok(())
    }

    /// Opens, pins or reads the image on the clipboard.
    pub(super) fn use_clipboard(&mut self, command: Command) -> Result<()> {
        let _ = command;
        Ok(())
    }
}
