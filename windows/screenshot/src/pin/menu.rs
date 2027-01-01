//! Everything that can be done with a pinned image, on a right click, and with the text in it.

use screenshot_reading::Offer;
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, HMENU, MENU_ITEM_FLAGS, MF_CHECKED, MF_GRAYED, MF_POPUP,
    MF_SEPARATOR, MF_STRING, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu,
};
use windows::core::{HSTRING, PCWSTR};

use crate::geometry::Point;
use crate::keyboard;
use crate::texts::{self, Text};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    Copy,
    Save,
    /// What is written in it.
    Read,
    Translate,
    /// In the editor.
    Edit,
    Larger,
    Smaller,
    /// As large as it was, and nothing shines through.
    Reset,
    /// A menu of its own, for those who have no wheel.
    Opacities,
    /// In percent.
    Opacity(u8),
    LetThrough,
    Close,
    CloseAll,
}

/// The groups of the menu, and the keys that do the same.
const ENTRIES: [Option<(Entry, Text, &str)>; 15] = [
    Some((Entry::Copy, texts::COPY, "Ctrl+C")),
    Some((Entry::Save, texts::SAVE, "Ctrl+S")),
    None,
    Some((Entry::Read, texts::MENU_TEXT, "O")),
    Some((Entry::Translate, texts::SELECTION_TRANSLATE, "T")),
    Some((Entry::Edit, texts::SELECTION_EDIT, "E")),
    None,
    Some((Entry::Larger, texts::EDITOR_ZOOM_IN, "Ctrl++")),
    Some((Entry::Smaller, texts::EDITOR_ZOOM_OUT, "Ctrl+-")),
    Some((Entry::Reset, texts::PIN_RESET, "Ctrl+0")),
    Some((Entry::Opacities, texts::ACCESS_PIN_OPACITY, "")),
    Some((Entry::LetThrough, texts::PIN_CLICK_THROUGH, "")),
    None,
    Some((Entry::Close, texts::PIN_CLOSE, "Esc")),
    Some((Entry::CloseAll, texts::PIN_CLOSE_ALL, "")),
];
/// The wheel finds everything in between.
const OPACITIES: [u8; 5] = [100, 80, 60, 40, 20];
/// The numbers of those begin here.
const FIRST_OPACITY: usize = 100;

/// How an image is at the moment.
#[derive(Debug, Clone, Copy)]
pub struct About {
    pub lets_through: bool,
    pub is_read: bool,
    /// From 0 to 1.
    pub opacity: f32,
}

/// What there is without the lines between the groups.
pub fn entries() -> impl Iterator<Item = (Entry, Text, &'static str)> {
    ENTRIES.iter().copied().flatten()
}

impl About {
    pub fn is_on(self, entry: Entry) -> bool {
        match entry {
            Entry::LetThrough => self.lets_through,
            Entry::Read => self.is_read,
            Entry::Opacity(percent) => (self.opacity * 100.0 - f32::from(percent)).abs() < 1.0,
            _ => false,
        }
    }
}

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

/// Waits until the user has chosen something, or nothing. `fill` gives each entry a number, from 1 on. The menu is next
/// to the pointer, unless somebody has opened it with a key.
fn choose(window: HWND, at: Option<Point>, fill: impl FnOnce(HMENU)) -> Option<usize> {
    // SAFETY: The menu lives until its choice is known.
    let chosen = unsafe {
        let list = CreatePopupMenu().ok()?;
        fill(list);
        let mut pointer = POINT::default();
        let _ = GetCursorPos(&mut pointer);
        let (x, y) = at.map_or((pointer.x, pointer.y), |at| (at.x, at.y));
        keyboard::borrow(window);
        let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON;
        let chosen = TrackPopupMenu(list, flags, x, y, None, window, None);
        let _ = DestroyMenu(list);
        chosen.0
    };
    usize::try_from(chosen).ok()?.checked_sub(1)
}

/// A menu inside another one, which goes together with it.
fn nest(list: HMENU, title: &str, fill: impl FnOnce(HMENU)) {
    // SAFETY: What stands for the inner menu is its handle, and the outer one takes it over.
    unsafe {
        let Ok(inner) = CreatePopupMenu() else { return };
        fill(inner);
        if AppendMenuW(list, MF_POPUP, inner.0.expose_provenance(), &HSTRING::from(title)).is_err() {
            let _ = DestroyMenu(inner);
        }
    }
}

/// What to do with the image. Some entries are on already.
pub fn ask(window: HWND, about: About, at: Option<Point>) -> Option<Entry> {
    let state = |entry: Entry| if about.is_on(entry) { MF_CHECKED } else { MF_STRING };
    let index = choose(window, at, |list| {
        for (index, entry) in ENTRIES.iter().enumerate() {
            let Some((entry, text, key)) = entry else {
                part(list);
                continue;
            };
            if *entry == Entry::Opacities {
                nest(list, text.get(), |inner| {
                    for (index, percent) in OPACITIES.into_iter().enumerate() {
                        let state = state(Entry::Opacity(percent));
                        add(inner, FIRST_OPACITY + index + 1, &format!("{percent}%"), state);
                    }
                });
                continue;
            }
            // What comes after a tab stands at the right end.
            let text = if key.is_empty() { text.get().to_owned() } else { format!("{}\t{key}", text.get()) };
            add(list, index + 1, &text, state(*entry));
        }
    })?;
    if let Some(percent) = index.checked_sub(FIRST_OPACITY) {
        return OPACITIES.get(percent).copied().map(Entry::Opacity);
    }
    ENTRIES.get(index).copied().flatten().map(|(entry, ..)| entry)
}

/// What to do with an address or a code, or else with what is selected.
pub fn ask_about_text(window: HWND, offer: Option<&Offer>, at: Option<Point>) -> Option<Choice> {
    let copy = (Choice::Copy, format!("{}\tCtrl+C", texts::COPY.get()));
    let choices = match offer {
        Some(offer) => {
            let open = offer.page.is_some().then(|| (Choice::Open, texts::READ_OPEN.get().to_owned()));
            open.into_iter().chain([copy]).collect::<Vec<_>>()
        }
        None => vec![copy, (Choice::SelectAll, format!("{}\tCtrl+A", texts::READ_SELECT_ALL.get()))],
    };
    let index = choose(window, at, |list| {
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
