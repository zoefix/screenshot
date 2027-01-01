//! Images that stay in front of everything until somebody closes them.

use windows::Win32::Foundation::HWND;

/// All of them.
#[derive(Debug, Default)]
pub struct Board;

impl Board {
    pub fn owns(&self, window: HWND) -> bool {
        let _ = window;
        false
    }

    pub fn clear(&mut self) {}
}
