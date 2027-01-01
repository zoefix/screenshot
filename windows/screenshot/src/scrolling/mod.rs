//! Long images: somebody scrolls, and what comes into sight is put together.

use windows::Win32::Foundation::HWND;

/// One that is being made.
#[derive(Debug)]
pub struct Roll;

impl Roll {
    pub fn owns(&self, window: HWND) -> bool {
        let _ = window;
        false
    }
}
