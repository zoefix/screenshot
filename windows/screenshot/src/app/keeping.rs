//! What the history has to do with everything else.

use std::path::PathBuf;

use screenshot_output::Shot;
use screenshot_settings::CaptureAction;
use windows::core::Result;

use super::App;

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

    /// A picture from elsewhere becomes a capture, and opens in the editor.
    pub(super) fn import(&mut self, picture: Shot) -> Result<()> {
        let _ = picture;
        Ok(())
    }

    pub(super) fn import_files(&mut self, files: Vec<PathBuf>) -> Result<()> {
        let _ = files;
        Ok(())
    }
}
