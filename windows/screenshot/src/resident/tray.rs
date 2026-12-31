//! The icon in the notification area and its menu.

use windows::Win32::Foundation::{HWND, LPARAM, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForSystem, GetSystemMetricsForDpi};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY, NIM_SETVERSION, NOTIFYICON_VERSION_4,
    NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyIcon, DestroyMenu, GetCursorPos, HICON, IMAGE_ICON, LR_DEFAULTCOLOR,
    LoadImageW, MF_SEPARATOR, MF_STRING, PostMessageW, SM_CXSMICON, SetForegroundWindow, TPM_BOTTOMALIGN, TPM_NONOTIFY,
    TPM_RETURNCMD, TPM_RIGHTBUTTON, TrackPopupMenu, WM_NULL,
};
use windows::core::{HSTRING, PCWSTR, Result};

use super::system::has_light_taskbar;
use crate::texts;

const NUMBER: u32 = 1;
/// The numbers of the icons in the resources of the program.
const ON_DARK: usize = 2;
const ON_LIGHT: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    Capture,
    Quit,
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
        data.szTip.iter_mut().zip("Screenshot".encode_utf16()).for_each(|(unit, letter)| *unit = letter);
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

    /// Shows the menu until something is chosen or it is dismissed.
    pub fn ask(&self) -> Option<Choice> {
        let capture = HSTRING::from(format!("{}\tCtrl+Shift+1", texts::CAPTURE.get()));
        let quit = HSTRING::from(texts::QUIT.get());
        // SAFETY: The menu lives until its choice is known.
        unsafe {
            let menu = CreatePopupMenu().ok()?;
            let _ = AppendMenuW(menu, MF_STRING, 1, &capture);
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
            let _ = AppendMenuW(menu, MF_STRING, 2, &quit);
            let mut place = POINT::default();
            let _ = GetCursorPos(&mut place);
            // Otherwise the menu would stay open when somebody clicks elsewhere.
            let _ = SetForegroundWindow(self.window);
            let flags = TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_BOTTOMALIGN;
            let chosen = TrackPopupMenu(menu, flags, place.x, place.y, None, self.window, None);
            let _ = PostMessageW(Some(self.window), WM_NULL, WPARAM(0), LPARAM(0));
            let _ = DestroyMenu(menu);
            match chosen.0 {
                1 => Some(Choice::Capture),
                2 => Some(Choice::Quit),
                _ => None,
            }
        }
    }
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
