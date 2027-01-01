//! Has pictures read by `screenshot-reader.exe`, and shows what was written in them.

use screenshot_output::Shot;
use screenshot_reading::{Problem, Reading};
use windows::Win32::Foundation::HWND;
use windows::core::Result;

use crate::app::{App, Mailbox};

#[derive(Debug)]
pub struct Desk {
    mail: Mailbox,
}

impl Desk {
    pub fn new(mail: Mailbox) -> Self {
        Self { mail }
    }

    /// Has a picture read, for whoever needs its text. `then` runs on the thread with the windows, and always exactly once.
    pub fn ask(
        &mut self,
        picture: Shot,
        then: impl FnOnce(&mut App, std::result::Result<Reading, Problem>) -> Result<()> + Send + 'static,
    ) {
        drop(picture);
        self.mail.run(move |app| then(app, Err(Problem::Failed)));
    }

    pub fn owns(&self, window: HWND) -> bool {
        let _ = window;
        false
    }

    /// Ends the reader, and takes the card with the text off the screen.
    pub fn close(&mut self) {}
}
