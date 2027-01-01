//! What the right button of the mouse opens on a text. The control has no menu of its own.

use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, MF_STRING, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON,
    TrackPopupMenu,
};
use windows::core::HSTRING;

use super::text_box::TextBox;
use crate::geometry::Point;
use crate::keyboard;
use crate::texts;

/// Returns what is to be copied. `card` is the window with the text. The menu is next to the pointer, unless somebody
/// has opened it with a key.
pub fn ask_about(card: HWND, text: &TextBox, at: Option<Point>) -> Option<String> {
    const COPY: usize = 1;
    const SELECT_ALL: usize = 2;
    // SAFETY: The menu lives until its choice is known.
    let chosen = unsafe {
        let list = CreatePopupMenu().ok()?;
        for (number, words) in [(COPY, texts::COPY), (SELECT_ALL, texts::READ_SELECT_ALL)] {
            let _ = AppendMenuW(list, MF_STRING, number, &HSTRING::from(words.get()));
        }
        let mut pointer = POINT::default();
        let _ = GetCursorPos(&mut pointer);
        let (x, y) = at.map_or((pointer.x, pointer.y), |at| (at.x, at.y));
        keyboard::borrow(card);
        let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON;
        let chosen = TrackPopupMenu(list, flags, x, y, None, card, None);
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
