//! Everything there is to choose about the window of the camera.

use screenshot_recording::{CameraLook, NamedDevice};
use screenshot_settings::{CameraCorner, CameraShape};
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, GetForegroundWindow, HMENU, MF_CHECKED, MF_POPUP,
    MF_SEPARATOR, MF_STRING, SetForegroundWindow, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu,
};
use windows::core::{HSTRING, PCSTR, PCWSTR, Result, w};

use super::texts::Texts;

/// In points. The wheel finds everything in between.
const SIZES: [(&str, f64); 4] = [
    ("record.camera.size.small", 100.0),
    ("record.camera.size.medium", 144.0),
    ("record.camera.size.large", 220.0),
    ("record.camera.size.huge", 320.0),
];
const SHAPES: [(&str, CameraShape); 2] =
    [("record.camera.shape.circle", CameraShape::Circle), ("record.camera.shape.square", CameraShape::Square)];
const CORNERS: [(&str, CameraCorner); 4] = [
    ("record.camera.corner.topLeft", CameraCorner::TopLeft),
    ("record.camera.corner.topRight", CameraCorner::TopRight),
    ("record.camera.corner.bottomLeft", CameraCorner::BottomLeft),
    ("record.camera.corner.bottomRight", CameraCorner::BottomRight),
];

#[derive(Debug, Clone, PartialEq)]
pub enum Choice {
    /// Its identifier, or an empty text for the one that the system names first.
    Camera(String),
    Shape(CameraShape),
    Size(f64),
    Corner(CameraCorner),
    Mirror,
    Hide,
}

/// A menu whose entries get their numbers one after the other, from 1 on.
struct List<'a> {
    texts: &'a Texts,
    choices: Vec<Choice>,
}

impl List<'_> {
    fn add(&mut self, menu: HMENU, text: &str, is_on: bool, choice: Choice) -> Result<()> {
        self.choices.push(choice);
        // A menu would take this letter for a mark below the next one.
        let text = HSTRING::from(text.replace('&', "&&"));
        let flags = if is_on { MF_STRING | MF_CHECKED } else { MF_STRING };
        // SAFETY: The menu is there, and takes a copy of the text.
        unsafe { AppendMenuW(menu, flags, self.choices.len(), &text) }
    }

    fn text(&self, key: &str) -> String {
        self.texts.get(key)
    }

    fn part(menu: HMENU) -> Result<()> {
        // SAFETY: As above.
        unsafe { AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null()) }
    }

    /// A menu within this one, which goes with it.
    fn within(&self, menu: HMENU, key: &str) -> Result<HMENU> {
        // SAFETY: As above.
        unsafe {
            let inner = CreatePopupMenu()?;
            AppendMenuW(menu, MF_POPUP, inner.0.expose_provenance(), &HSTRING::from(self.text(key)))?;
            Ok(inner)
        }
    }

    fn fill(&mut self, menu: HMENU, look: &CameraLook, cameras: &[NamedDevice]) -> Result<()> {
        let usual = self.text("studio.recording.microphone.system");
        self.add(menu, &usual, look.camera.is_empty(), Choice::Camera(String::new()))?;
        if !cameras.is_empty() {
            Self::part(menu)?;
        }
        for camera in cameras {
            self.add(menu, &camera.name, camera.id == look.camera, Choice::Camera(camera.id.clone()))?;
        }
        Self::part(menu)?;
        for (key, shape) in SHAPES {
            self.add(menu, &self.text(key), shape == look.shape, Choice::Shape(shape))?;
        }
        Self::part(menu)?;
        let sizes = self.within(menu, "record.camera.size")?;
        for (key, size) in SIZES {
            self.add(sizes, &self.text(key), (size - look.size).abs() < 0.5, Choice::Size(size))?;
        }
        let corners = self.within(menu, "record.camera.corner")?;
        for (key, corner) in CORNERS {
            self.add(corners, &self.text(key), corner == look.corner, Choice::Corner(corner))?;
        }
        self.add(menu, &self.text("record.camera.mirrored"), look.is_mirrored, Choice::Mirror)?;
        Self::part(menu)?;
        self.add(menu, &self.text("record.camera.hide"), false, Choice::Hide)
    }
}

/// Waits until the user has chosen something, or nothing.
pub fn ask(window: HWND, look: &CameraLook, cameras: &[NamedDevice], texts: &Texts) -> Option<Choice> {
    let mut list = List { texts, choices: Vec::new() };
    // SAFETY: The menu lives until the choice is known.
    let chosen = unsafe {
        let menu = CreatePopupMenu().ok()?;
        let result = list.fill(menu, look, cameras);
        let mut place = POINT::default();
        let _ = GetCursorPos(&mut place);
        // Only a menu of the window in front goes when somebody clicks elsewhere. Afterwards the one from before gets
        // the keyboard back.
        let before = GetForegroundWindow();
        let _ = SetForegroundWindow(window);
        let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON;
        let chosen =
            if result.is_ok() { TrackPopupMenu(menu, flags, place.x, place.y, None, window, None).0 } else { 0 };
        let _ = DestroyMenu(menu);
        let _ = SetForegroundWindow(before);
        chosen
    };
    let index = usize::try_from(chosen).ok()?.checked_sub(1)?;
    list.choices.get(index).cloned()
}

/// Menus follow the user's choice of light or dark, as in the program that stays open. There is no documented way for
/// that, but this one has been the same since 2019.
pub fn follow_colors() {
    const SET_PREFERRED_APP_MODE: usize = 135;
    const ALLOW_DARK: i32 = 1;
    // SAFETY: The function exists under this number since Windows 10 1903, which is older than what this program runs
    // on.
    unsafe {
        let Ok(library) = LoadLibraryExW(w!("uxtheme.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) else { return };
        let number = PCSTR(std::ptr::without_provenance(SET_PREFERRED_APP_MODE));
        if let Some(function) = GetProcAddress(library, number) {
            let set: extern "system" fn(i32) -> i32 = std::mem::transmute(function);
            set(ALLOW_DARK);
        }
    }
}
