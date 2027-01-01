//! What the right button of the mouse opens on a text. The control has no menu of its own.

use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, MF_STRING, SetForegroundWindow, TPM_NONOTIFY,
    TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu,
};
use windows::core::HSTRING;

use super::text_box::TextBox;
use crate::texts;

/// Returns what is to be copied. `card` is the window with the text.
pub fn ask_about(card: HWND, text: &TextBox) -> Option<String> {
    const COPY: usize = 1;
    const SELECT_ALL: usize = 2;
    // SAFETY: The menu lives until its choice is known.
    let chosen = unsafe {
        let list = CreatePopupMenu().ok()?;
        for (number, words) in [(COPY, texts::COPY), (SELECT_ALL, texts::READ_SELECT_ALL)] {
            let _ = AppendMenuW(list, MF_STRING, number, &HSTRING::from(words.get()));
        }
        let mut place = POINT::default();
        let _ = GetCursorPos(&mut place);
        let _ = SetForegroundWindow(card);
        let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON;
        let chosen = TrackPopupMenu(list, flags, place.x, place.y, None, card, None);
        let _ = DestroyMenu(list);
        chosen.0 as usize
    };
    text.focus();
    match chosen {
        COPY => return Some(text.chosen()),
        SELECT_ALL => text.select_all(),
        _ => {}
    }
    None
}
