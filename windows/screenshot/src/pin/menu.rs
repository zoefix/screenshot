//! Everything that can be done with a pinned image, on a right click.

use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, MF_CHECKED, MF_SEPARATOR, MF_STRING, SetForegroundWindow,
    TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu,
};
use windows::core::{HSTRING, PCWSTR};

use crate::texts::{self, Text};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    Copy,
    /// What is written in it.
    Read,
    /// In the editor.
    Edit,
    /// As large as it was, and nothing shines through.
    Reset,
    LetThrough,
    Close,
    CloseAll,
}

/// The groups of the menu, and the keys that do the same.
const ENTRIES: [Option<(Entry, Text, &str)>; 9] = [
    Some((Entry::Copy, texts::COPY, "Ctrl+C")),
    Some((Entry::Read, texts::MENU_TEXT, "O")),
    Some((Entry::Edit, texts::SELECTION_EDIT, "E")),
    None,
    Some((Entry::Reset, texts::PIN_RESET, "Ctrl+0")),
    Some((Entry::LetThrough, texts::PIN_CLICK_THROUGH, "")),
    None,
    Some((Entry::Close, texts::PIN_CLOSE, "Esc")),
    Some((Entry::CloseAll, texts::PIN_CLOSE_ALL, "")),
];

/// Waits until the user has chosen something, or nothing.
pub fn ask(window: HWND, lets_through: bool) -> Option<Entry> {
    // SAFETY: The menu lives until its choice is known.
    let chosen = unsafe {
        let list = CreatePopupMenu().ok()?;
        for (index, entry) in ENTRIES.iter().enumerate() {
            let _ = match entry {
                Some((entry, text, key)) => {
                    let is_on = *entry == Entry::LetThrough && lets_through;
                    let flags = if is_on { MF_STRING | MF_CHECKED } else { MF_STRING };
                    // What comes after a tab stands at the right end.
                    let text = if key.is_empty() { text.get().to_owned() } else { format!("{}\t{key}", text.get()) };
                    AppendMenuW(list, flags, index + 1, &HSTRING::from(text))
                }
                None => AppendMenuW(list, MF_SEPARATOR, 0, PCWSTR::null()),
            };
        }
        let mut place = POINT::default();
        let _ = GetCursorPos(&mut place);
        let _ = SetForegroundWindow(window);
        let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON;
        let chosen = TrackPopupMenu(list, flags, place.x, place.y, None, window, None);
        let _ = DestroyMenu(list);
        chosen.0
    };
    let index = usize::try_from(chosen).ok()?.checked_sub(1)?;
    ENTRIES.get(index).copied().flatten().map(|(entry, ..)| entry)
}
