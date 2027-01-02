//! The icon in the notification area.

use windows::Win32::Foundation::HWND;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{GetDpiForSystem, GetSystemMetricsForDpi};
use windows::Win32::UI::Shell::{
    NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIIF_LARGE_ICON, NIIF_RESPECT_QUIET_TIME, NIIF_USER,
    NIM_ADD, NIM_DELETE, NIM_MODIFY, NIM_SETVERSION, NOTIFYICON_VERSION_4, NOTIFYICONDATAW, Shell_NotifyIconW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, HICON, IMAGE_ICON, LR_DEFAULTCOLOR, LoadImageW, SM_CXICON, SM_CXSMICON, SYSTEM_METRICS_INDEX,
};
use windows::core::{PCWSTR, Result};

use super::system::has_light_taskbar;
use super::touch::{Touch, Touches};

const NUMBER: u32 = 1;
/// The numbers of the icons in the resources of the program.
const APP: usize = 1;
const ON_DARK: usize = 2;
const ON_LIGHT: usize = 3;
const RECORDING: usize = 4;
const PAUSED: usize = 5;
/// What the icon is called as long as there is nothing else to say.
const NAME: &str = "Screenshot";

/// What the icon tells from afar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Usual,
    /// Red, because something on the screen is recorded.
    Recording,
    Paused,
}

#[derive(Debug)]
pub struct Tray {
    window: HWND,
    message: u32,
    icon: HICON,
    /// The icon of the app next to what it announces, as soon as there has been something.
    portrait: Option<HICON>,
    look: Look,
    tip: String,
    /// Whether the taskbar says where something was done with the icon, as it does since Windows Vista.
    has_places: bool,
    touches: Touches,
}

fn icon_for(look: Look) -> Result<HICON> {
    let number = match look {
        Look::Usual if has_light_taskbar() => ON_LIGHT,
        Look::Usual => ON_DARK,
        Look::Recording => RECORDING,
        Look::Paused => PAUSED,
    };
    load(number, SM_CXSMICON)
}

/// `side` is the one of this kind of icons.
fn load(number: usize, side: SYSTEM_METRICS_INDEX) -> Result<HICON> {
    // SAFETY: A number below 65536 stands for a resource with that number.
    unsafe {
        let side = GetSystemMetricsForDpi(side, GetDpiForSystem());
        let name = PCWSTR(std::ptr::without_provenance(number));
        let handle = LoadImageW(Some(GetModuleHandleW(None)?.into()), name, IMAGE_ICON, side, side, LR_DEFAULTCOLOR)?;
        Ok(HICON(handle.0))
    }
}

impl Tray {
    /// The procedure of `window` gets `message` whenever something is done with the icon. The taskbar calls it without any
    /// detour, so the message is never in the queue.
    pub fn new(window: HWND, message: u32) -> Result<Self> {
        let (look, tip, touches) = (Look::Usual, NAME.to_owned(), Touches::default());
        Ok(Self { window, message, icon: icon_for(look)?, portrait: None, look, tip, has_places: false, touches })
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
        copy(&self.tip, &mut data.szTip);
        data
    }

    /// Also when the taskbar has started anew and has forgotten all icons. Returns whether the icon is there.
    pub fn add(&mut self) -> bool {
        let data = self.data();
        // SAFETY: The structure is complete.
        unsafe {
            // It can only be added once, but nobody knows what a taskbar that has taken too long to answer has done.
            let is_there =
                Shell_NotifyIconW(NIM_ADD, &data).as_bool() || Shell_NotifyIconW(NIM_MODIFY, &data).as_bool();
            self.has_places = Shell_NotifyIconW(NIM_SETVERSION, &data).as_bool();
            is_there
        }
    }

    /// What somebody means by what the taskbar has said with the two parameters of its message.
    pub fn read(&mut self, place: usize, event: isize) -> Option<Touch> {
        self.touches.read(place, event, self.has_places)
    }

    /// Says how a recording is going, or nothing with `None`.
    pub fn show(&mut self, look: Look, tip: Option<&str>) -> Result<()> {
        let tip = tip.unwrap_or(NAME);
        if (self.look, self.tip.as_str()) == (look, tip) {
            return Ok(());
        }
        tip.clone_into(&mut self.tip);
        if std::mem::replace(&mut self.look, look) != look {
            return self.refresh();
        }
        // SAFETY: The structure is complete.
        let _ = unsafe { Shell_NotifyIconW(NIM_MODIFY, &self.data()) };
        Ok(())
    }

    /// The colors of the taskbar may have changed.
    pub fn refresh(&mut self) -> Result<()> {
        let old = std::mem::replace(&mut self.icon, icon_for(self.look)?);
        // SAFETY: The old icon is given up only when it is no longer shown.
        unsafe {
            let _ = Shell_NotifyIconW(NIM_MODIFY, &self.data());
            let _ = DestroyIcon(old);
        }
        Ok(())
    }

    /// Tells something in the corner of the screen, and returns whether the taskbar has taken it. There has to be a `body`, or
    /// nothing would be shown. A click on it arrives as `NIN_BALLOONUSERCLICK`.
    pub fn announce(&mut self, title: &str, body: &str) -> bool {
        if self.portrait.is_none() {
            self.portrait = load(APP, SM_CXICON).ok();
        }
        let mut data = self.data();
        data.uFlags |= NIF_INFO;
        data.dwInfoFlags = NIIF_RESPECT_QUIET_TIME;
        // Without one of its own it would get the icon from the taskbar, which is refused for being too small.
        if let Some(portrait) = self.portrait {
            data.dwInfoFlags |= NIIF_USER | NIIF_LARGE_ICON;
            data.hBalloonIcon = portrait;
        }
        copy(title, &mut data.szInfoTitle);
        copy(body, &mut data.szInfo);
        // SAFETY: The structure is complete.
        unsafe { Shell_NotifyIconW(NIM_MODIFY, &data).as_bool() }
    }
}

/// As much of a text as there is room for, with a zero at the end.
fn copy(text: &str, place: &mut [u16]) {
    let room = place.len() - 1;
    place.iter_mut().zip(text.encode_utf16().take(room)).for_each(|(unit, letter)| *unit = letter);
}

impl Drop for Tray {
    fn drop(&mut self) {
        // SAFETY: All of them were made by this object.
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &self.data());
            for icon in self.portrait.into_iter().chain([self.icon]) {
                let _ = DestroyIcon(icon);
            }
        }
    }
}
