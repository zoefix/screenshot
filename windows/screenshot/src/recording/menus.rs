//! What there is to choose about a recording, in menus that open next to the bar. A choice counts at once.

use std::collections::BTreeMap;

use screenshot_recording::{Devices, NamedDevice};
use screenshot_settings::{CameraCorner, CameraShape, ImageScale, RecordFormat, Settings, ShownKeys};
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetWindowDisplayAffinity, HMENU, MF_CHECKED, MF_POPUP, MF_SEPARATOR,
    MF_STRING, SetWindowDisplayAffinity, TPM_BOTTOMALIGN, TPM_RETURNCMD, TPM_RIGHTBUTTON, TPM_TOPALIGN, TPM_VERTICAL,
    TPMPARAMS, TrackPopupMenuEx, WDA_EXCLUDEFROMCAPTURE,
};
use windows::core::{HSTRING, PCWSTR};

use super::bar::{Button, Side, name_of};
use super::changes::Change;
use crate::geometry::Area;
use crate::texts::{self, Text};

/// The diameters of the camera, in points. The wheel finds everything in between.
const SIZES: [(Text, f64); 4] = [
    (texts::RECORD_CAMERA_SIZE_SMALL, 100.0),
    (texts::RECORD_CAMERA_SIZE_MEDIUM, 144.0),
    (texts::RECORD_CAMERA_SIZE_LARGE, 220.0),
    (texts::RECORD_CAMERA_SIZE_HUGE, 320.0),
];
const CORNERS: [(Text, CameraCorner); 4] = [
    (texts::RECORD_CAMERA_CORNER_TOP_LEFT, CameraCorner::TopLeft),
    (texts::RECORD_CAMERA_CORNER_TOP_RIGHT, CameraCorner::TopRight),
    (texts::RECORD_CAMERA_CORNER_BOTTOM_LEFT, CameraCorner::BottomLeft),
    (texts::RECORD_CAMERA_CORNER_BOTTOM_RIGHT, CameraCorner::BottomRight),
];
const FORMATS: [(Text, RecordFormat); 5] = [
    (texts::RECORD_FORMAT_MP4, RecordFormat::Mp4),
    (texts::RECORD_FORMAT_HEVC, RecordFormat::Hevc),
    (texts::RECORD_FORMAT_GIF, RecordFormat::Gif),
    (texts::RECORD_FORMAT_WEBP, RecordFormat::Webp),
    (texts::RECORD_FORMAT_APNG, RecordFormat::Apng),
];
const RATES: [u32; 2] = [30, 60];
const COUNTDOWNS: [u32; 3] = [0, 3, 5];

#[derive(Debug, Clone, PartialEq)]
pub enum Choice {
    Change(Change),
    /// Throws away what there is, and begins again.
    Restart,
    Discard,
}

#[derive(Debug)]
pub enum Line {
    Entry {
        text: String,
        is_on: bool,
        choice: Choice,
    },
    Divider,
    /// Opens another menu.
    More(Text, Vec<Line>),
}

/// Writes lines that change a setting, and marks those that are so already.
struct Writer<'a>(&'a Settings);

impl Writer<'_> {
    fn line(&self, text: impl Into<String>, change: Change) -> Line {
        Line::Entry { text: text.into(), is_on: change.is_on(self.0), choice: Choice::Change(change) }
    }

    /// What comes after a tab stands at the right end.
    fn noted(&self, text: &str, note: Text, change: Change) -> Line {
        self.line(format!("{text}\t{}", note.get()), change)
    }

    /// Whichever the system prefers, or a certain one.
    fn devices(&self, devices: &[NamedDevice], change: impl Fn(String) -> Change) -> Vec<Line> {
        let first = self.line(texts::STUDIO_RECORDING_MICROPHONE_SYSTEM.get(), change(String::new()));
        let divider = (!devices.is_empty()).then_some(Line::Divider);
        // A menu would take this letter for a mark below the next one.
        let others = devices.iter().map(|device| self.line(device.name.replace('&', "&&"), change(device.id.clone())));
        [first].into_iter().chain(divider).chain(others).collect()
    }
}

/// The menu of a button, which is empty if it has none.
pub fn lines(button: Button, settings: &Settings, devices: &Devices) -> Vec<Line> {
    match button {
        Button::Microphone => Writer(settings).devices(&devices.microphones, Change::WhichMicrophone),
        Button::Camera => camera(settings, &devices.cameras),
        Button::Keys => keys(settings),
        Button::Format => options(settings),
        Button::More => more(),
        _ => Vec::new(),
    }
}

/// What the other program needs for the menu of the camera's window, which it makes itself. The keys are those that the
/// texts have everywhere.
pub fn camera_texts() -> BTreeMap<&'static str, &'static str> {
    const KEYS: [&str; 16] = [
        "record.camera.corner",
        "record.camera.corner.bottomLeft",
        "record.camera.corner.bottomRight",
        "record.camera.corner.topLeft",
        "record.camera.corner.topRight",
        "record.camera.hide",
        "record.camera.mirrored",
        "record.camera.picture",
        "record.camera.shape.circle",
        "record.camera.shape.square",
        "record.camera.size",
        "record.camera.size.huge",
        "record.camera.size.large",
        "record.camera.size.medium",
        "record.camera.size.small",
        "studio.recording.microphone.system",
    ];
    KEYS.iter().filter_map(|&key| Some((key, Text::by_key(key)?.get()))).collect()
}

fn camera(settings: &Settings, devices: &[NamedDevice]) -> Vec<Line> {
    let writer = Writer(settings);
    let mut lines = writer.devices(devices, Change::WhichCamera);
    let sizes = SIZES.map(|(text, size)| writer.line(text.get(), Change::CameraSize(size)));
    let corners = CORNERS.map(|(text, corner)| writer.line(text.get(), Change::CameraPlace(corner)));
    let is_mirrored = Change::CameraIsMirrored(true).is_on(settings);
    lines.extend([
        Line::Divider,
        writer.line(texts::RECORD_CAMERA_SHAPE_CIRCLE.get(), Change::CameraShape(CameraShape::Circle)),
        writer.line(texts::RECORD_CAMERA_SHAPE_SQUARE.get(), Change::CameraShape(CameraShape::Square)),
        Line::Divider,
        Line::More(texts::RECORD_CAMERA_SIZE, sizes.into()),
        Line::More(texts::RECORD_CAMERA_CORNER, corners.into()),
        Line::Entry {
            text: texts::RECORD_CAMERA_MIRRORED.get().to_owned(),
            is_on: is_mirrored,
            choice: Choice::Change(Change::CameraIsMirrored(!is_mirrored)),
        },
    ]);
    lines
}

fn keys(settings: &Settings) -> Vec<Line> {
    let writer = Writer(settings);
    let shortcuts = Change::Keys(ShownKeys::Shortcuts);
    vec![
        writer.line(texts::RECORD_KEYS_OFF.get(), Change::Keys(ShownKeys::Off)),
        writer.noted(texts::RECORD_KEYS_SHORTCUTS.get(), texts::RECORD_KEYS_SHORTCUTS_NOTE, shortcuts),
        writer.noted(texts::RECORD_KEYS_ALL.get(), texts::RECORD_KEYS_ALL_NOTE, Change::Keys(ShownKeys::All)),
    ]
}

/// The format, and everything that has no button of its own.
fn options(settings: &Settings) -> Vec<Line> {
    let writer = Writer(settings);
    let seconds = |seconds: u32| match seconds {
        0 => texts::RECORD_COUNTDOWN_NONE.get().to_owned(),
        seconds => texts::RECORD_COUNTDOWN_VALUE.with(&seconds.to_string()),
    };
    let formats = FORMATS.map(|(note, format)| writer.noted(name_of(format), note, Change::Format(format)));
    let scales = [(texts::STUDIO_SCALE_NATIVE, ImageScale::Native), (texts::STUDIO_SCALE_SINGLE, ImageScale::Single)];
    let scales = scales.map(|(text, scale)| writer.line(text.get(), Change::Scale(scale)));
    let rates = RATES.map(|rate| writer.line(rate.to_string(), Change::Rate(rate)));
    let countdowns = COUNTDOWNS.map(|time| writer.line(seconds(time), Change::Countdown(time)));
    let more = [
        Line::Divider,
        Line::More(texts::RECORD_RATE, rates.into()),
        Line::More(texts::STUDIO_STYLE_SCALE, scales.into()),
        Line::More(texts::RECORD_COUNTDOWN, countdowns.into()),
    ];
    formats.into_iter().chain(more).collect()
}

/// What can be done with a movie that nobody wants.
fn more() -> Vec<Line> {
    let line = |text: Text, choice: Choice| Line::Entry { text: text.get().to_owned(), is_on: false, choice };
    vec![line(texts::RECORD_RESTART, Choice::Restart), line(texts::RECORD_DISCARD, Choice::Discard)]
}

/// Each choice gets the number that it has in the list, from 1 on.
fn fill(menu: HMENU, lines: Vec<Line>, choices: &mut Vec<Choice>) {
    for line in lines {
        // SAFETY: The menu is there, takes a copy of the text, and takes the inner menu along when it goes.
        let _ = unsafe {
            match line {
                Line::Divider => AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null()),
                Line::Entry { text, is_on, choice } => {
                    choices.push(choice);
                    let state = if is_on { MF_CHECKED } else { MF_STRING };
                    AppendMenuW(menu, MF_STRING | state, choices.len(), &HSTRING::from(text))
                }
                Line::More(title, lines) => CreatePopupMenu().and_then(|inner| {
                    fill(inner, lines, choices);
                    AppendMenuW(menu, MF_POPUP, inner.0.expose_provenance(), &HSTRING::from(title.get()))
                }),
            }
        };
    }
}

/// A window that no picture shows has menus that no picture shows either. The system says this of a menu as soon as it
/// is on the screen.
pub fn hide_menu(owner: HWND, menu: LPARAM) {
    let menu = HWND(std::ptr::with_exposed_provenance_mut(menu.0 as usize));
    let mut affinity = 0;
    // SAFETY: Both windows belong to this thread, and the number is only filled in.
    unsafe {
        if GetWindowDisplayAffinity(owner, &mut affinity).is_ok() && affinity == WDA_EXCLUDEFROMCAPTURE.0 {
            let _ = SetWindowDisplayAffinity(menu, WDA_EXCLUDEFROMCAPTURE);
        }
    }
}

/// Waits until somebody has chosen something, or nothing. The menu opens at a button, on one side of the bar, and never
/// lies on it. `window` has the keyboard.
pub fn ask(window: HWND, lines: Vec<Line>, button: Area, bar: Area, side: Side) -> Option<Choice> {
    let mut choices = Vec::new();
    let (place, top) = match side {
        Side::Above => (TPM_BOTTOMALIGN, bar.top),
        Side::Below => (TPM_TOPALIGN, bar.bottom),
    };
    let flags = TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_VERTICAL | place;
    let about = TPMPARAMS {
        cbSize: size_of::<TPMPARAMS>() as u32,
        rcExclude: RECT { left: bar.left, top: bar.top, right: bar.right, bottom: bar.bottom },
    };
    // SAFETY: The menu lives until the choice is known, and the window belongs to this thread.
    let chosen = unsafe {
        let menu = CreatePopupMenu().ok()?;
        fill(menu, lines, &mut choices);
        let chosen = TrackPopupMenuEx(menu, flags.0, button.left, top, window, Some(&about));
        let _ = DestroyMenu(menu);
        chosen.0
    };
    let index = usize::try_from(chosen).ok()?.checked_sub(1)?;
    (index < choices.len()).then(|| choices.swap_remove(index))
}
