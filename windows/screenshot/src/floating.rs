//! A window that lies above all others without taking the keyboard, for what the app has to show outside of a selection.

use screenshot_access::Scene;
use windows::Win32::Foundation::{HWND, RECT, TRUE};
use windows::Win32::Graphics::Dwm::{DWMWA_TRANSITIONS_FORCEDISABLED, DwmSetWindowAttribute};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, GetWindowRect, SW_SHOWNA, SWP_NOACTIVATE, SWP_NOZORDER, SetWindowDisplayAffinity,
    SetWindowPos, ShowWindow, WDA_EXCLUDEFROMCAPTURE, WDA_NONE, WS_EX_LAYERED, WS_EX_NOACTIVATE,
    WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};
use windows::core::{HSTRING, Result};

use crate::access::Voice;
use crate::app::CLASS;
use crate::canvas::{Easel, Target};
use crate::geometry::Area;
use crate::keyboard::is_at;

#[derive(Debug)]
pub struct Floating {
    pub window: HWND,
    // These go before the window.
    voice: Voice,
    pub target: Option<Target>,
}

/// What the pointer does to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Touch {
    /// Everything goes to the window below.
    None,
    Takes,
}

impl Floating {
    /// `is_secret` keeps it out of the captures of all programs. `title` is for screen readers, and must not be the name of
    /// the app: with that, another start of it finds the window that listens.
    pub fn new(easel: &Easel, title: &str, place: Area, touch: Touch, is_secret: bool) -> Result<Self> {
        let through = if touch == Touch::None { WS_EX_LAYERED | WS_EX_TRANSPARENT } else { Default::default() };
        // SAFETY: The window belongs to this thread and is destroyed by `drop`.
        let window = unsafe {
            let window = CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_NOREDIRECTIONBITMAP | through,
                CLASS,
                &HSTRING::from(title),
                WS_POPUP,
                place.left,
                place.top,
                place.width(),
                place.height(),
                None,
                None,
                Some(GetModuleHandleW(None)?.into()),
                None,
            )?;
            let yes = TRUE;
            let size = size_of_val(&yes) as u32;
            let _ = DwmSetWindowAttribute(window, DWMWA_TRANSITIONS_FORCEDISABLED, (&raw const yes).cast(), size);
            window
        };
        let mut floating = Self { window, voice: Voice::new(window, title), target: None };
        if is_secret {
            floating.set_secret(true);
        }
        floating.target = Some(easel.target(window)?);
        Ok(floating)
    }

    /// Keeps it out of the captures of all programs from the next frame on, or lets them see it again.
    pub fn set_secret(&self, is_secret: bool) {
        // SAFETY: The window belongs to this thread.
        unsafe {
            let _ = SetWindowDisplayAffinity(self.window, if is_secret { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE });
        }
    }

    pub fn move_to(&self, place: Area) {
        let flags = SWP_NOACTIVATE | SWP_NOZORDER;
        // SAFETY: The window belongs to this thread.
        unsafe {
            let _ = SetWindowPos(self.window, None, place.left, place.top, place.width(), place.height(), flags);
        }
    }

    pub fn show(&self) {
        // SAFETY: The window belongs to this thread.
        unsafe {
            let _ = ShowWindow(self.window, SW_SHOWNA);
        }
    }

    // MARK: For those who cannot see it

    /// Tells whoever listens what is in it now.
    pub fn tell(&self, scene: impl FnOnce() -> Scene) {
        self.voice.tell(scene);
    }

    /// Has something read aloud that people can only see.
    pub fn announce(&self, words: &str, is_urgent: bool) {
        self.voice.announce(words, is_urgent);
    }

    /// On the desktop.
    pub fn place(&self) -> Area {
        let mut place = RECT::default();
        // SAFETY: The window belongs to this thread, and the place is only filled in.
        let _ = unsafe { GetWindowRect(self.window, &mut place) };
        Area { left: place.left, top: place.top, right: place.right, bottom: place.bottom }
    }

    pub fn has_keyboard(&self) -> bool {
        is_at(self.window)
    }
}

impl Drop for Floating {
    fn drop(&mut self) {
        self.voice.end();
        self.target = None;
        // SAFETY: The window belongs to this thread.
        unsafe {
            let _ = DestroyWindow(self.window);
        }
    }
}
