//! Everything that can be done with a pinned image, on a right click, and with the text in it.

use screenshot_reading::Offer;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, HMENU, MENU_ITEM_FLAGS, MF_CHECKED, MF_GRAYED,
    MF_SEPARATOR, MF_STRING, SetForegroundWindow, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu,
};
use windows::core::{HSTRING, PCWSTR};

use crate::texts::{self, Text};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    Copy,
    /// What is written in it.
    Read,
    Translate,
    /// In the editor.
    Edit,
    /// As large as it was, and nothing shines through.
    Reset,
    LetThrough,
    Close,
    CloseAll,
}

/// The groups of the menu, and the keys that do the same.
const ENTRIES: [Option<(Entry, Text, &str)>; 10] = [
    Some((Entry::Copy, texts::COPY, "Ctrl+C")),
    Some((Entry::Read, texts::MENU_TEXT, "O")),
    Some((Entry::Translate, texts::SELECTION_TRANSLATE, "T")),
    Some((Entry::Edit, texts::SELECTION_EDIT, "E")),
    None,
    Some((Entry::Reset, texts::PIN_RESET, "Ctrl+0")),
    Some((Entry::LetThrough, texts::PIN_CLICK_THROUGH, "")),
    None,
    Some((Entry::Close, texts::PIN_CLOSE, "Esc")),
    Some((Entry::CloseAll, texts::PIN_CLOSE_ALL, "")),
];

/// What can be done with a part of the text, or with an address or a code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    /// The web page that it leads to.
    Open,
    Copy,
    SelectAll,
}

/// `number` is what comes back when somebody chooses it.
fn add(list: HMENU, number: usize, text: &str, flags: MENU_ITEM_FLAGS) {
    // SAFETY: The menu is there, and takes a copy of the text.
    let _ = unsafe { AppendMenuW(list, MF_STRING | flags, number, &HSTRING::from(text)) };
}

/// A line between two groups.
fn part(list: HMENU) {
    // SAFETY: As above.
    let _ = unsafe { AppendMenuW(list, MF_SEPARATOR, 0, PCWSTR::null()) };
}

/// Waits until the user has chosen something, or nothing. `fill` gives each entry a number, from 1 on.
fn choose(window: HWND, fill: impl FnOnce(HMENU)) -> Option<usize> {
    // SAFETY: The menu lives until its choice is known.
    let chosen = unsafe {
        let list = CreatePopupMenu().ok()?;
        fill(list);
        let mut place = POINT::default();
        let _ = GetCursorPos(&mut place);
        let _ = SetForegroundWindow(window);
        let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON;
        let chosen = TrackPopupMenu(list, flags, place.x, place.y, None, window, None);
        let _ = DestroyMenu(list);
        chosen.0
    };
    usize::try_from(chosen).ok()?.checked_sub(1)
}

/// What to do with the image. Some entries are on already.
pub fn ask(window: HWND, lets_through: bool, is_read: bool) -> Option<Entry> {
    let index = choose(window, |list| {
        for (index, entry) in ENTRIES.iter().enumerate() {
            let Some((entry, text, key)) = entry else {
                part(list);
                continue;
            };
            let is_on = match entry {
                Entry::LetThrough => lets_through,
                Entry::Read => is_read,
                _ => false,
            };
            // What comes after a tab stands at the right end.
            let text = if key.is_empty() { text.get().to_owned() } else { format!("{}\t{key}", text.get()) };
            add(list, index + 1, &text, if is_on { MF_CHECKED } else { MF_STRING });
        }
    })?;
    ENTRIES.get(index).copied().flatten().map(|(entry, ..)| entry)
}

/// What to do with an address or a code, or else with what is selected.
pub fn ask_about_text(window: HWND, offer: Option<&Offer>) -> Option<Choice> {
    let copy = (Choice::Copy, format!("{}\tCtrl+C", texts::COPY.get()));
    let choices = match offer {
        Some(offer) => {
            let open = offer.page.is_some().then(|| (Choice::Open, texts::READ_OPEN.get().to_owned()));
            open.into_iter().chain([copy]).collect::<Vec<_>>()
        }
        None => vec![copy, (Choice::SelectAll, format!("{}\tCtrl+A", texts::READ_SELECT_ALL.get()))],
    };
    let index = choose(window, |list| {
        if let Some(offer) = offer {
            // A menu would take this letter for a mark below the next one.
            add(list, 0, &offer.title.replace('&', "&&"), MF_GRAYED);
            part(list);
        }
        for (index, (_, text)) in choices.iter().enumerate() {
            add(list, index + 1, text, MF_STRING);
        }
    })?;
    choices.get(index).map(|(choice, _)| *choice)
}
