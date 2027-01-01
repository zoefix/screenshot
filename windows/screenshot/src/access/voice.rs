//! What a window has to say to those who cannot see it.

use screenshot_access::{Scene, Speaker};
use windows::Win32::Foundation::HWND;

use super::ASKED;

/// One that is silent belongs to a window without a name, which has nothing in it that anybody would miss.
#[derive(Debug, Default)]
pub struct Voice(Option<Speaker>);

impl Voice {
    pub fn new(window: HWND, title: &str) -> Self {
        Self((!title.is_empty()).then(|| Speaker::new(window, ASKED, title)))
    }

    /// Tells whoever listens what is in the window now. Nobody has to make a scene as long as nobody does.
    pub fn tell(&self, scene: impl FnOnce() -> Scene) {
        if let Some(speaker) = &self.0 {
            speaker.show(scene);
        }
    }

    /// Has something read aloud that people can only see. What is `urgent` interrupts everything else.
    pub fn announce(&self, words: &str, is_urgent: bool) {
        if let Some(speaker) = &self.0 {
            speaker.say(words, "state", is_urgent);
        }
    }

    /// Before the window goes.
    pub fn end(&mut self) {
        self.0 = None;
    }
}
