//! The icon in the notification area and its menu.

use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForSystem, GetSystemMetricsForDpi};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIIF_LARGE_ICON, NIIF_RESPECT_QUIET_TIME, NIIF_USER,
    NIM_ADD, NIM_DELETE, NIM_MODIFY, NIM_SETVERSION, NOTIFYICON_VERSION_4, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyIcon, DestroyMenu, GetCursorPos, HICON, HMENU, IMAGE_ICON, LR_DEFAULTCOLOR,
    LoadImageW, MF_ENABLED, MF_GRAYED, MF_POPUP, MF_SEPARATOR, MF_STRING, PostMessageW, SM_CXSMICON,
    SetForegroundWindow, TPM_BOTTOMALIGN, TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, WM_NULL,
};
use windows::core::{HSTRING, PCWSTR, Result};

use super::system::has_light_taskbar;
use crate::commands::Command;
use crate::texts;

const NUMBER: u32 = 1;
/// The numbers of the icons in the resources of the program.
const ON_DARK: usize = 2;
const ON_LIGHT: usize = 3;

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
    /// Whether pinned images can be seen, if there are any.
    pub shows_pins: Option<bool>,
}

#[derive(Debug)]
pub struct Tray {
    window: HWND,
    message: u32,
    icon: HICON,
}

fn load() -> Result<HICON> {
    let number = if has_light_taskbar() { ON_LIGHT } else { ON_DARK };
    // SAFETY: A number below 65536 stands for a resource with that number.
    unsafe {
        let side = GetSystemMetricsForDpi(SM_CXSMICON, GetDpiForSystem());
        let name = PCWSTR(std::ptr::without_provenance(number));
        let handle = LoadImageW(Some(GetModuleHandleW(None)?.into()), name, IMAGE_ICON, side, side, LR_DEFAULTCOLOR)?;
        Ok(HICON(handle.0))
    }
}

impl Tray {
    /// `window` gets `message` whenever something is done with the icon.
    pub fn new(window: HWND, message: u32) -> Result<Self> {
        let tray = Self { window, message, icon: load()? };
        tray.add();
        Ok(tray)
    }

    fn data(&self) -> NOTIFYICONDATAW {
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.window,
            uID: NUMBER,
            uFlags: NIF_ICON | NIF_MESSAGE | NIF_TIP | NIF_SHOWTIP,
            uCallbackMessage: self.message,
            hIcon: self.icon,
            ..Default::default()
        };
        data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        copy("Screenshot", &mut data.szTip);
        data
    }

    /// Also when the taskbar has started anew and has forgotten all icons.
    pub fn add(&self) {
        let data = self.data();
        // SAFETY: The structure is complete.
        unsafe {
            let _ = Shell_NotifyIconW(NIM_ADD, &data);
            let _ = Shell_NotifyIconW(NIM_SETVERSION, &data);
        }
    }

    /// The colors of the taskbar may have changed.
    pub fn refresh(&mut self) -> Result<()> {
        let old = std::mem::replace(&mut self.icon, load()?);
        // SAFETY: The old icon is given up only when it is no longer shown.
        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &self.data());
            let _ = DestroyIcon(old);
        }
        Ok(())
    }

    /// Tells something in the corner of the screen. A click on it arrives as `NIN_BALLOONUSERCLICK`.
    pub fn announce(&self, title: &str, body: &str) {
        let mut data = self.data();
        data.uFlags |= NIF_INFO;
        data.dwInfoFlags = NIIF_USER | NIIF_LARGE_ICON | NIIF_RESPECT_QUIET_TIME;
        copy(title, &mut data.szInfoTitle);
        copy(body, &mut data.szInfo);
        // SAFETY: The structure is complete.
        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &data);
        }
    }

    /// Shows the menu until something is chosen or it is dismissed.
    pub fn ask(&self, menu: &Menu) -> Option<Command> {
        let usual = [
            (Command::Capture, texts::CAPTURE),
            (Command::Window, texts::WINDOW),
            (Command::Screen, texts::SCREEN),
            (Command::Repeat, texts::REPEAT),
            (Command::Text, texts::MENU_TEXT),
        ];
        // SAFETY: The menus live until the choice is known, and the outer one takes the inner one along.
        unsafe {
            let list = CreatePopupMenu().ok()?;
            let add = |list: HMENU, command: Command, text: &str| {
                let key = menu.keys.iter().find(|(known, _)| *known == command);
                let text = key.map_or_else(|| text.to_owned(), |(_, key)| format!("{text}\t{key}"));
                let state = if command == Command::Repeat && !menu.can_repeat { MF_GRAYED } else { MF_ENABLED };
                let _ = AppendMenuW(list, MF_STRING | state, command.number(), &HSTRING::from(text));
            };
            let divide = || {
                let _ = AppendMenuW(list, MF_SEPARATOR, 0, PCWSTR::null());
            };
            usual.into_iter().for_each(|(command, text)| add(list, command, text.get()));
            let more = |title: &str, commands: &[(Command, String)]| -> Option<()> {
                let inner = CreatePopupMenu().ok()?;
                commands.iter().for_each(|(command, text)| add(inner, *command, text));
                let state = if commands.is_empty() { MF_GRAYED } else { MF_ENABLED };
                let _ = AppendMenuW(list, MF_POPUP | state, inner.0.expose_provenance(), &HSTRING::from(title));
                Some(())
            };
            let seconds =
                [3, 5, 10].map(|time| (Command::Delayed(time), texts::DELAYED_SECONDS.with(&time.to_string())));
            more(texts::DELAYED.get(), &seconds)?;
            divide();
            let clipboard = [
                (Command::ClipboardEdit, texts::SELECTION_EDIT),
                (Command::ClipboardPin, texts::SELECTION_PIN),
                (Command::ClipboardText, texts::SELECTION_READ),
            ];
            more(texts::MENU_CLIPBOARD.get(), &clipboard.map(|(command, text)| (command, text.get().to_owned())))?;
            let recent: Vec<_> = (0..).map(Command::Recent).zip(menu.recent.iter().map(|name| shown(name))).collect();
            more(texts::MENU_RECENT.get(), &recent)?;
            add(list, Command::History, texts::MENU_HISTORY.get());
            add(list, Command::OpenFolder, texts::FOLDER.get());
            divide();
            if let Some(is_shown) = menu.shows_pins {
                let change = if is_shown {
                    (Command::HidePins, texts::MENU_PINS_HIDE)
                } else {
                    (Command::ShowPins, texts::MENU_PINS_SHOW)
                };
                add(list, change.0, change.1.get());
                add(list, Command::ClosePins, texts::PIN_CLOSE_ALL.get());
                divide();
            }
            if let Some(version) = &menu.update {
                add(list, Command::Update, &texts::UPDATE.with(version));
            }
            add(list, Command::Settings, texts::SETTINGS.get());
            add(list, Command::Quit, texts::QUIT.get());

            let mut place = POINT::default();
            let _ = GetCursorPos(&mut place);
            // Otherwise the menu would stay open when somebody clicks elsewhere.
            let _ = SetForegroundWindow(self.window);
            let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN;
            let chosen = TrackPopupMenu(list, flags, place.x, place.y, None, self.window, None);
            let _ = PostMessageW(Some(self.window), WM_NULL, WPARAM(0), LPARAM(0));
            let _ = DestroyMenu(list);
            Command::from_number(usize::try_from(chosen.0).unwrap_or(0))
        }
    }
}

/// In a menu one of these signs stands for a line below the next letter, and two of them for the sign itself.
fn shown(name: &str) -> String {
    name.replace('&', "&&")
}

/// As much of a text as there is room for, with a zero at the end.
fn copy(text: &str, place: &mut [u16]) {
    let room = place.len() - 1;
    place.iter_mut().zip(text.encode_utf16().take(room)).for_each(|(unit, letter)| *unit = letter);
}

impl Drop for Tray {
    fn drop(&mut self) {
        // SAFETY: Both were made by this object.
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &self.data());
            let _ = DestroyIcon(self.icon);
        }
    }
}
