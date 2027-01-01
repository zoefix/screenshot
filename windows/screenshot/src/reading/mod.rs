//! Has pictures read by `screenshot-reader.exe`, and shows what was written in them.

use windows::Win32::Foundation::HWND;

use crate::app::Mailbox;

#[derive(Debug)]
pub struct Desk {
    mail: Mailbox,
}

impl Desk {
    pub fn new(mail: Mailbox) -> Self {
        Self { mail }
    }

    pub fn owns(&self, window: HWND) -> bool {
        let _ = window;
        false
    }

    /// Ends the reader, and takes the card with the text off the screen.
    pub fn close(&mut self) {}
}
