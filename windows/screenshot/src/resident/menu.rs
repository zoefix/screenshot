//! The menu of the icon, in the same order as on the Mac.

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, HMENU, MENU_ITEM_FLAGS, MF_CHECKED, MF_ENABLED, MF_GRAYED, MF_POPUP,
    MF_SEPARATOR, MF_STRING, PostMessageW, SetForegroundWindow, TPM_BOTTOMALIGN, TPM_NONOTIFY, TPM_RETURNCMD,
    TPM_RIGHTBUTTON, TrackPopupMenu, WM_NULL,
};
use windows::core::{HSTRING, PCWSTR};

use crate::commands::Command;
use crate::geometry::Point;
use crate::texts::{self, Text};

/// How far a recording is, for the menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Filming {
    /// Somebody still chooses what is going to be in the movie, or waits for it to begin.
    Choosing,
    Recording {
        is_paused: bool,
        is_drawing: bool,
    },
}

/// What the menu says besides the usual.
#[derive(Debug, Default)]
pub struct Menu {
    /// The hot keys of commands, as they are written in menus.
    pub keys: Vec<(Command, String)>,
    pub can_repeat: bool,
    /// The version that can be installed.
    pub update: Option<String>,
    /// The names of the last captures, the newest first.
    pub recent: Vec<String>,
    /// There is a window of this program that the keyboard can go to.
    pub has_windows: bool,
    /// Whether pinned images can be seen, if there are any.
    pub shows_pins: Option<bool>,
    pub filming: Option<Filming>,
    /// Whether the last seconds are kept, and how many of them.
    pub has_replay: bool,
    pub replay_seconds: u32,
}

impl Menu {
    /// Shows the menu there until something is chosen or it is dismissed. `window` belongs to this thread.
    pub fn ask(&self, window: HWND, place: Point) -> Option<Command> {
        let list = self.list()?;
        let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN;
        // SAFETY: The menu lives until the choice is known.
        let chosen = unsafe {
            // Otherwise the menu would stay open when somebody clicks elsewhere.
            let _ = SetForegroundWindow(window);
            let chosen = TrackPopupMenu(list.handle, flags, place.x, place.y, None, window, None);
            let _ = PostMessageW(Some(window), WM_NULL, WPARAM(0), LPARAM(0));
            chosen
        };
        Command::from_number(usize::try_from(chosen.0).unwrap_or(0))
    }

    fn list(&self) -> Option<List<'_>> {
        let list = List::new(self)?;
        if let Some(version) = &self.update {
            list.add(Command::Update, &texts::UPDATE.with(version));
            list.divide();
        }
        let filming = filming(self.filming);
        filming.iter().for_each(|(command, text)| list.add(*command, text.get()));
        if !filming.is_empty() {
            list.divide();
        }
        list.add(Command::Capture, texts::CAPTURE.get());
        list.add(Command::Window, texts::WINDOW.get());
        list.add(Command::Screen, texts::SCREEN.get());
        list.add(Command::Repeat, texts::REPEAT.get());
        let seconds = [3, 5, 10].map(|time| (Command::Delayed(time), texts::DELAYED_SECONDS.with(&time.to_string())));
        list.nest(texts::DELAYED.get(), &seconds)?;
        list.divide();
        list.add(Command::Text, texts::MENU_TEXT.get());
        list.add(Command::Translate, texts::SELECTION_TRANSLATE.get());
        if self.filming.is_none() {
            list.add(Command::Record, texts::MENU_RECORD.get());
        }
        list.add(Command::Replay, texts::REPLAY.get());
        if self.has_replay {
            list.add(Command::SaveReplay, &texts::REPLAY_SAVE.with(&self.replay_seconds.to_string()));
        }
        list.divide();
        if self.has_windows {
            list.add(Command::FloatingWindow, texts::ACCESS_WINDOWS.get());
        }
        if let Some(is_shown) = self.shows_pins {
            let (command, text) = if is_shown {
                (Command::HidePins, texts::MENU_PINS_HIDE)
            } else {
                (Command::ShowPins, texts::MENU_PINS_SHOW)
            };
            list.add(command, text.get());
            list.add(Command::ClosePins, texts::PIN_CLOSE_ALL.get());
        }
        if self.has_windows || self.shows_pins.is_some() {
            list.divide();
        }
        let clipboard = [
            (Command::ClipboardEdit, texts::SELECTION_EDIT),
            (Command::ClipboardText, texts::SELECTION_READ),
            (Command::ClipboardTranslate, texts::SELECTION_TRANSLATE),
            (Command::ClipboardPin, texts::SELECTION_PIN),
        ];
        list.nest(texts::MENU_CLIPBOARD.get(), &clipboard.map(|(command, text)| (command, text.get().to_owned())))?;
        let recent: Vec<_> = (0..).map(Command::Recent).zip(self.recent.iter().map(|name| shown(name))).collect();
        list.nest(texts::MENU_RECENT.get(), &recent)?;
        list.add(Command::History, texts::MENU_HISTORY.get());
        list.add(Command::OpenFolder, texts::FOLDER.get());
        list.divide();
        list.add(Command::Settings, texts::SETTINGS.get());
        list.add(Command::Quit, texts::QUIT.get());
        Some(list)
    }
}

/// A menu of the system that is put together, and gone in the end with everything in it.
struct List<'a> {
    handle: HMENU,
    about: &'a Menu,
}

impl<'a> List<'a> {
    fn new(about: &'a Menu) -> Option<Self> {
        // SAFETY: This object is the only one that has the menu.
        let handle = unsafe { CreatePopupMenu() }.ok()?;
        Some(Self { handle, about })
    }

    fn append(&self, flags: MENU_ITEM_FLAGS, number: usize, text: &str) {
        // SAFETY: The system copies the text. What stands for a menu inside this one is its handle.
        let _ = unsafe { AppendMenuW(self.handle, flags, number, &HSTRING::from(text)) };
    }

    fn add(&self, command: Command, text: &str) {
        let key = self.about.keys.iter().find(|(known, _)| *known == command);
        let text = key.map_or_else(|| text.to_owned(), |(_, key)| format!("{text}\t{key}"));
        let state = match command {
            Command::Repeat if !self.about.can_repeat => MF_GRAYED,
            Command::Replay if self.about.has_replay => MF_CHECKED,
            _ => MF_ENABLED,
        };
        self.append(MF_STRING | state, command.number(), &text);
    }

    fn divide(&self) {
        // SAFETY: A line has no text.
        let _ = unsafe { AppendMenuW(self.handle, MF_SEPARATOR, 0, PCWSTR::null()) };
    }

    /// A menu inside this one.
    fn nest(&self, title: &str, entries: &[(Command, String)]) -> Option<()> {
        let inner = Self::new(self.about)?;
        entries.iter().for_each(|(command, text)| inner.add(*command, text));
        let state = if entries.is_empty() { MF_GRAYED } else { MF_ENABLED };
        self.append(MF_POPUP | state, inner.handle.0.expose_provenance(), title);
        // It goes together with this one from now on.
        std::mem::forget(inner);
        Some(())
    }
}

impl Drop for List<'_> {
    fn drop(&mut self) {
        // SAFETY: Nobody shows the menu any more.
        let _ = unsafe { DestroyMenu(self.handle) };
    }
}

/// What can be done with a recording. The first entry ends it, wherever its bar is.
fn filming(filming: Option<Filming>) -> Vec<(Command, Text)> {
    match filming {
        None => Vec::new(),
        Some(Filming::Choosing) => {
            vec![(Command::Record, texts::RECORD_START), (Command::DiscardRecording, texts::CANCEL)]
        }
        Some(Filming::Recording { is_paused, is_drawing }) => vec![
            (Command::StopRecording, texts::RECORD_STOP),
            (Command::PauseRecording, if is_paused { texts::RECORD_RESUME } else { texts::RECORD_PAUSE }),
            (Command::Draw, if is_drawing { texts::RECORD_DRAW_END } else { texts::RECORD_DRAW }),
            (Command::RestartRecording, texts::RECORD_RESTART),
            (Command::DiscardRecording, texts::RECORD_DISCARD),
            (Command::RecordControls, texts::RECORD_CONTROLS),
        ],
    }
}

/// In a menu one of these signs stands for a line below the next letter, and two of them for the sign itself.
fn shown(name: &str) -> String {
    name.replace('&', "&&")
}
