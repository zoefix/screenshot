//! The window of a card. Unlike those with glass it is an ordinary one, because the texts in it are controls of the
//! system. What is drawn around them lies above them, and lets them shine through.

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, TRUE, WPARAM};
use windows::Win32::Graphics::Dwm::{
    DWMWA_BORDER_COLOR, DWMWA_TRANSITIONS_FORCEDISABLED, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
    DWMWINDOWATTRIBUTE, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Gdi::{DC_BRUSH, FillRect, GetStockObject, HBRUSH, HDC, SetDCBrushColor};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, EN_CHANGE, GW_CHILD, GW_HWNDNEXT, GetClientRect, GetCursorPos,
    GetWindow, GetWindowRect, HWND_TOPMOST, IDC_ARROW, IsWindowVisible, LoadCursorW, MA_ACTIVATE, MA_NOACTIVATE,
    PostMessageW, RegisterClassW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW,
    SetWindowDisplayAffinity, SetWindowPos, WDA_EXCLUDEFROMCAPTURE, WM_CLOSE, WM_COMMAND, WM_ERASEBKGND,
    WM_MOUSEACTIVATE, WM_NOTIFY, WNDCLASSW, WS_CLIPCHILDREN, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::{HSTRING, PCWSTR, Result, w};

use super::text_box::{self, TYPED};
use crate::canvas::{Easel, Target};
use crate::geometry::{Area, Size};

pub const CLASS: PCWSTR = w!("io.github.zoefix.screenshot.text");
/// That of the glass without a picture behind it. Blue, green and red.
pub const GROUND: COLORREF = COLORREF(0x24_21_21);
const BORDER: COLORREF = COLORREF(0x4A_46_46);

#[derive(Debug)]
pub struct Frame {
    pub window: HWND,
    // Goes before the window.
    pub target: Option<Target>,
    /// The system cuts the corners and draws the edge. Before Windows 11 it does neither.
    pub is_round: bool,
}

/// Whether the system knows this at all.
fn set<T>(window: HWND, attribute: DWMWINDOWATTRIBUTE, value: T) -> bool {
    let size = size_of::<T>() as u32;
    // SAFETY: The value is there during the call and has the size that is given.
    unsafe { DwmSetWindowAttribute(window, attribute, (&raw const value).cast(), size).is_ok() }
}

impl Frame {
    /// `is_secret` keeps it out of the captures of all programs, and `title` is for those that read the screen to people.
    pub fn new(easel: &Easel, title: &str, size: Size, is_secret: bool, is_calm: bool) -> Result<Self> {
        // SAFETY: The window belongs to this thread and is destroyed by `drop`.
        let window = unsafe {
            let instance = GetModuleHandleW(None)?;
            // Is there already when this is not the first card.
            RegisterClassW(&WNDCLASSW {
                lpfnWndProc: Some(procedure),
                hInstance: instance.into(),
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                lpszClassName: CLASS,
                ..Default::default()
            });
            CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
                CLASS,
                &HSTRING::from(title),
                WS_POPUP | WS_CLIPCHILDREN,
                0,
                0,
                size.width,
                size.height,
                None,
                None,
                Some(instance.into()),
                None,
            )?
        };
        let mut frame = Self { window, target: None, is_round: false };
        frame.is_round = set(window, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND);
        set(window, DWMWA_BORDER_COLOR, BORDER);
        if is_calm {
            set(window, DWMWA_TRANSITIONS_FORCEDISABLED, TRUE);
        }
        if is_secret {
            // SAFETY: The window belongs to this thread.
            let _ = unsafe { SetWindowDisplayAffinity(window, WDA_EXCLUDEFROMCAPTURE) };
        }
        frame.target = Some(easel.target(window)?);
        Ok(frame)
    }

    pub fn move_to(&self, place: Area) {
        let flags = SWP_NOACTIVATE | SWP_NOZORDER;
        // SAFETY: The window belongs to this thread.
        unsafe {
            let _ = SetWindowPos(self.window, None, place.left, place.top, place.width(), place.height(), flags);
        }
    }

    /// In front of everything, or right behind a window that covers the screen. The keyboard stays where it is.
    pub fn show(&self, cover: Option<HWND>) {
        let flags = SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW;
        // SAFETY: The window belongs to this thread.
        unsafe {
            let _ = SetWindowPos(self.window, Some(cover.unwrap_or(HWND_TOPMOST)), 0, 0, 0, 0, flags);
        }
    }

    /// From the text to the buttons, which are no windows.
    pub fn focus(&self) {
        // SAFETY: The window belongs to this thread.
        let _ = unsafe { SetFocus(Some(self.window)) };
    }
}

impl Drop for Frame {
    fn drop(&mut self) {
        self.target = None;
        // SAFETY: The window belongs to this thread. Its children go with it.
        unsafe {
            let _ = DestroyWindow(self.window);
        }
    }
}

/// Whether the pointer is over a text.
unsafe fn is_on_text(window: HWND) -> bool {
    let mut pointer = POINT::default();
    // SAFETY: Only asks, and the system fills in both structures.
    unsafe {
        let _ = GetCursorPos(&mut pointer);
        let mut next = GetWindow(window, GW_CHILD);
        while let Ok(text) = next {
            let mut area = RECT::default();
            let is_there = IsWindowVisible(text).as_bool() && GetWindowRect(text, &mut area).is_ok();
            let (across, down) = (area.left..area.right, area.top..area.bottom);
            if is_there && across.contains(&pointer.x) && down.contains(&pointer.y) {
                return true;
            }
            next = GetWindow(text, GW_HWNDNEXT);
        }
    }
    false
}

/// Only for messages that come directly. All others are handled where they are taken from the queue.
unsafe extern "system" fn procedure(window: HWND, message: u32, first: WPARAM, second: LPARAM) -> LRESULT {
    // SAFETY: The system calls this with a window of this class, on its own thread, and with what belongs to the
    // message.
    unsafe {
        match message {
            WM_NOTIFY => text_box::answer(window, second),
            // The upper half says what has happened. Only drafts tell this.
            WM_COMMAND if first.0 as u32 >> 16 == EN_CHANGE => {
                let _ = PostMessageW(Some(window), TYPED, WPARAM(0), LPARAM(0));
                LRESULT(0)
            }
            // A click into the text takes the keyboard, and one on a button leaves it where it is.
            WM_MOUSEACTIVATE => LRESULT(if is_on_text(window) { MA_ACTIVATE } else { MA_NOACTIVATE } as isize),
            WM_ERASEBKGND => {
                let context = HDC(std::ptr::with_exposed_provenance_mut(first.0));
                let mut area = RECT::default();
                let _ = GetClientRect(window, &mut area);
                SetDCBrushColor(context, GROUND);
                FillRect(context, &area, HBRUSH(GetStockObject(DC_BRUSH).0));
                LRESULT(1)
            }
            // Whoever wants it gone tells the card.
            WM_CLOSE => LRESULT(0),
            _ => DefWindowProcW(window, message, first, second),
        }
    }
}
