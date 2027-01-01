//! What opens at the button with the languages, and on a right click: everything there is to do with a translation.

use screenshot_translate::{Language, is_same};
use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, HMENU, MF_CHECKED, MF_GRAYED, MF_POPUP, MF_SEPARATOR, MF_STRING,
    SetForegroundWindow, TPM_BOTTOMALIGN, TPM_RETURNCMD, TPM_RIGHTBUTTON, TPM_TOPALIGN, TPM_VERTICAL, TPMPARAMS,
    TrackPopupMenuEx,
};
use windows::core::{HSTRING, PCWSTR};

use super::command::{Command, Mode};
use super::helper::Helper;
use super::status::Action;
use crate::geometry::{Area, Point};
use crate::texts::{self, Text};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    Command(Command),
    /// About what is in the way.
    Action(Action),
    /// BCP 47: into this one from now on.
    Language(String),
    /// Once more with whoever translates.
    Refine,
    /// The card of the block that the menu is about.
    Open,
    CopyBlock,
    Restore(bool),
}

#[derive(Debug)]
pub enum Line {
    Entry {
        text: String,
        is_on: bool,
        can_use: bool,
        choice: Choice,
    },
    Divider,
    /// Opens another menu.
    More(Text, Vec<Line>),
}

/// What the menus have to know.
#[derive(Debug)]
pub struct About<'a> {
    pub mode: Mode,
    pub actions: &'a [Action],
    pub has_picture: bool,
    pub has_text: bool,
    /// The one under the pointer: whether it is translated, and whether it shows its original all the same.
    pub block: Option<(bool, bool)>,
    /// BCP 47.
    pub target: &'a str,
    /// Those on top, and all others.
    pub languages: (Vec<Language>, Vec<Language>),
    /// Who could do better.
    pub idle: Option<Helper>,
}

/// Where a menu opens.
#[derive(Debug, Clone, Copy)]
pub enum Place {
    At(Point),
    /// At a button of a bar, and never on that bar.
    Beside {
        button: Area,
        bar: Area,
        is_below: bool,
    },
}

/// What comes after the tab stands at the right end.
fn entry(text: &str, key: &str, choice: Choice) -> Line {
    let text = if key.is_empty() { text.to_owned() } else { format!("{text}\t{key}") };
    Line::Entry { text, is_on: false, can_use: true, choice }
}

impl Line {
    fn on(self, is_on: bool) -> Self {
        if let Self::Entry { text, can_use, choice, .. } = self {
            Self::Entry { text, is_on, can_use, choice }
        } else {
            self
        }
    }

    fn usable(self, can_use: bool) -> Self {
        if let Self::Entry { text, is_on, choice, .. } = self {
            Self::Entry { text, is_on, can_use, choice }
        } else {
            self
        }
    }
}

impl About<'_> {
    /// The languages, and who translates.
    pub fn languages(&self) -> Vec<Line> {
        let line = |language: &Language| {
            let is_on = is_same(&language.tag, self.target);
            entry(&language.name, "", Choice::Language(language.tag.clone())).on(is_on)
        };
        let (recent, others) = &self.languages;
        let mut lines: Vec<Line> = recent.iter().map(line).collect();
        lines.push(Line::Divider);
        lines.extend(others.iter().map(line));
        lines.push(Line::Divider);
        if let Some(helper) = self.idle {
            let text = helper.in_text(texts::TRANSLATE_REFINE.with(helper.title()));
            lines.push(entry(&text, "", Choice::Refine));
        }
        lines.push(entry(texts::TRANSLATE_SETTINGS.get(), "", Choice::Command(Command::Settings)));
        lines
    }

    /// About what is in the way, about the block under the pointer, and about all of it.
    pub fn everything(&self) -> Vec<Line> {
        let command = |text: Text, key: &str, command: Command| entry(text.get(), key, Choice::Command(command));
        let mut lines: Vec<Line> =
            self.actions.iter().map(|action| entry(action.name(), "", Choice::Action(*action))).collect();
        if !lines.is_empty() {
            lines.push(Line::Divider);
        }
        if let Some((is_translated, is_restored)) = self.block {
            lines.extend([
                entry(texts::TRANSLATE_CARD_OPEN.get(), "", Choice::Open),
                entry(texts::TRANSLATE_CARD_COPY_TRANSLATION.get(), "", Choice::CopyBlock),
                entry(texts::TRANSLATE_CARD_ORIGINAL.get(), "", Choice::Restore(!is_restored))
                    .on(is_restored)
                    .usable(is_translated),
                Line::Divider,
            ]);
        }
        let mode =
            |mode: Mode| entry(mode.name(), mode.key(), Choice::Command(Command::Show(mode))).on(mode == self.mode);
        lines.extend(Mode::ALL.map(mode));
        lines.extend([
            Line::Divider,
            command(texts::TRANSLATE_COPY_PICTURE, "Ctrl+C", Command::CopyPicture).usable(self.has_picture),
            command(texts::TRANSLATE_COPY_TEXT, "Ctrl+Shift+C", Command::CopyText).usable(self.has_text),
            command(texts::SAVE, "S", Command::Save).usable(self.has_picture),
            command(texts::SELECTION_PIN, "P", Command::Pin).usable(self.has_picture),
            command(texts::SELECTION_EDIT, "E", Command::Edit).usable(self.has_picture),
            Line::Divider,
            Line::More(texts::TRANSLATION_TARGET, self.languages()),
            Line::Divider,
            command(texts::CLOSE, "Esc", Command::Close),
        ]);
        lines
    }
}

/// Each choice gets the number that it has in the list, from 1 on.
fn fill(menu: HMENU, lines: Vec<Line>, choices: &mut Vec<Choice>) {
    for line in lines {
        // SAFETY: The menu is there, takes a copy of the text, and takes the inner menu along when it goes.
        let _ = unsafe {
            match line {
                Line::Divider => AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null()),
                Line::Entry { text, is_on, can_use, choice } => {
                    choices.push(choice);
                    let state = if is_on { MF_CHECKED } else { MF_STRING };
                    let state = state | if can_use { MF_STRING } else { MF_GRAYED };
                    // A menu would take this letter for a mark below the next one.
                    AppendMenuW(menu, MF_STRING | state, choices.len(), &HSTRING::from(text.replace('&', "&&")))
                }
                Line::More(title, lines) => CreatePopupMenu().and_then(|inner| {
                    fill(inner, lines, choices);
                    AppendMenuW(menu, MF_POPUP, inner.0.expose_provenance(), &HSTRING::from(title.get()))
                }),
            }
        };
    }
}

/// Waits until somebody has chosen something, or nothing. `window` belongs to this thread, and has the keyboard from now
/// on.
pub fn ask(window: HWND, lines: Vec<Line>, place: Place) -> Option<Choice> {
    let mut choices = Vec::new();
    let (corner, side, bar) = match place {
        Place::At(point) => (point, TPM_TOPALIGN, Area::new(point, Default::default())),
        Place::Beside { button, bar, is_below: true } => (Point::new(button.left, bar.bottom), TPM_TOPALIGN, bar),
        Place::Beside { button, bar, is_below: false } => (Point::new(button.left, bar.top), TPM_BOTTOMALIGN, bar),
    };
    let flags = TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_VERTICAL | side;
    let about = TPMPARAMS {
        cbSize: size_of::<TPMPARAMS>() as u32,
        rcExclude: RECT { left: bar.left, top: bar.top, right: bar.right, bottom: bar.bottom },
    };
    // SAFETY: The menu lives until the choice is known, and the window belongs to this thread.
    let chosen = unsafe {
        let menu = CreatePopupMenu().ok()?;
        fill(menu, lines, &mut choices);
        let _ = SetForegroundWindow(window);
        let chosen = TrackPopupMenuEx(menu, flags.0, corner.x, corner.y, window, Some(&about));
        let _ = DestroyMenu(menu);
        chosen.0
    };
    let index = usize::try_from(chosen).ok()?.checked_sub(1)?;
    (index < choices.len()).then(|| choices.swap_remove(index))
}
