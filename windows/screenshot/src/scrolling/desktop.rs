//! The real mouse and the real windows, for a page that turns by itself.

use std::mem::size_of;

use windows::Win32::Foundation::{CloseHandle, HANDLE, HWND, POINT};
use windows::Win32::Security::{GetTokenInformation, TOKEN_ELEVATION, TOKEN_QUERY, TokenElevation};
use windows::Win32::System::Threading::{
    GetCurrentProcessId, OpenProcess, OpenProcessToken, PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetLastInputInfo, INPUT, INPUT_0, INPUT_MOUSE, LASTINPUTINFO, MOUSEEVENTF_HWHEEL, MOUSEEVENTF_WHEEL, MOUSEINPUT,
    SendInput,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GA_ROOT, GetAncestor, GetMessageTime, GetWindowThreadProcessId, MOUSEWHEEL_ROUTING_MOUSE_POS,
    SPI_GETMOUSEWHEELROUTING, SPI_GETWHEELSCROLLCHARS, SPI_GETWHEELSCROLLLINES, SYSTEM_PARAMETERS_INFO_ACTION,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SetForegroundWindow, SystemParametersInfoW, WHEEL_DELTA, WindowFromPoint,
};
use windows::core::Result;

use super::turning::World;
use crate::geometry::Point;
use crate::monitors;

/// A hand that only rests on the mouse moves the pointer by a few pixels.
const JITTER: i32 = 8;
/// The clock of the system goes on in steps of about 16 milliseconds, and its input comes a moment after it was sent.
const DELAY: i32 = 20;

#[derive(Debug)]
pub struct Desktop {
    /// What the wheel has to do for a line: down, and to the right.
    line: [i32; 2],
    /// Where the pointer was put, and where it was seen last.
    home: Point,
    pointer: Point,
    /// Everything before this moment was done by this program, or before the page began to turn.
    own: u32,
}

/// A number in the settings of the system.
fn setting(name: SYSTEM_PARAMETERS_INFO_ACTION, otherwise: u32) -> u32 {
    let mut value = otherwise;
    // SAFETY: The system writes a number for all of the names that are used here.
    let result = unsafe {
        SystemParametersInfoW(name, 0, Some((&raw mut value).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0))
    };
    if result.is_ok() { value } else { otherwise }
}

/// When anybody has used the mouse or the keyboard last, in milliseconds. It tells nothing else, and whoever asks needs
/// no hook that sees every key.
fn last_input() -> u32 {
    let mut about = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    // SAFETY: The structure has the size it says.
    let _ = unsafe { GetLastInputInfo(&mut about) };
    about.dwTime
}

/// Whether one moment comes after another. The clock begins anew every 49 days.
fn is_after(time: u32, other: u32, by: i32) -> bool {
    time.wrapping_sub(other).cast_signed() > by
}

fn handle(window: usize) -> HWND {
    HWND(std::ptr::with_exposed_provenance_mut(window))
}

fn process(window: HWND) -> u32 {
    let mut process = 0;
    // SAFETY: Only fills in the number.
    unsafe { GetWindowThreadProcessId(window, Some(&mut process)) };
    process
}

impl Desktop {
    pub fn new() -> Self {
        // The users of both settings have chosen how many lines a whole notch is.
        let line = [(SPI_GETWHEELSCROLLLINES, 3), (SPI_GETWHEELSCROLLCHARS, 3)]
            .map(|(name, usual)| (WHEEL_DELTA / setting(name, usual).clamp(1, 12)) as i32);
        let home = monitors::pointer();
        let mut desktop = Self { line, home, pointer: home, own: 0 };
        desktop.claim();
        desktop
    }

    /// What has happened so far was no user who wants to take over.
    fn claim(&mut self) {
        let last = last_input();
        // SAFETY: Only asks for the time of the message that this is the answer to.
        let now = unsafe { GetMessageTime() }.cast_unsigned();
        self.own = if is_after(last, now, 0) { last } else { now };
    }
}

impl World for Desktop {
    fn pointer(&self) -> Point {
        monitors::pointer()
    }

    fn set_pointer(&mut self, place: Point) {
        monitors::set_pointer(place);
        (self.home, self.pointer) = (place, place);
        self.claim();
    }

    fn window(&self, place: Point) -> usize {
        // SAFETY: Only asks.
        let (window, own) = unsafe {
            (GetAncestor(WindowFromPoint(POINT { x: place.x, y: place.y }), GA_ROOT), GetCurrentProcessId())
        };
        if process(window) == own { 0 } else { window.0.expose_provenance() }
    }

    fn owner(&self, window: usize) -> Option<u32> {
        Some(process(handle(window))).filter(|&process| process != 0)
    }

    fn is_touched(&mut self) -> bool {
        let pointer = monitors::pointer();
        if (pointer.x - self.home.x).abs().max((pointer.y - self.home.y).abs()) > JITTER {
            return true;
        }
        if std::mem::replace(&mut self.pointer, pointer) != pointer {
            // That was only the hand, and not a key or a button.
            self.claim();
            return false;
        }
        is_after(last_input(), self.own, DELAY)
    }

    fn turn(&mut self, ticks: i32, is_sideways: bool) {
        // Away from the user is up, which is the other way.
        let (amount, flags) = if is_sideways {
            (ticks * self.line[1], MOUSEEVENTF_HWHEEL)
        } else {
            (-ticks * self.line[0], MOUSEEVENTF_WHEEL)
        };
        let input = MOUSEINPUT { mouseData: amount.cast_unsigned(), dwFlags: flags, ..Default::default() };
        let input = INPUT { r#type: INPUT_MOUSE, Anonymous: INPUT_0 { mi: input } };
        // SAFETY: The structure is complete.
        unsafe { SendInput(&[input], size_of::<INPUT>() as i32) };
        self.claim();
    }
}

/// Some people let the wheel turn the window that has the keyboard instead of the one below the pointer. Then the page
/// needs the keyboard.
pub fn prepare(page: usize) {
    if setting(SPI_GETMOUSEWHEELROUTING, MOUSEWHEEL_ROUTING_MOUSE_POS) != MOUSEWHEEL_ROUTING_MOUSE_POS {
        // SAFETY: A window that is gone by now is an error and nothing else.
        let _ = unsafe { SetForegroundWindow(handle(page)) };
    }
}

/// Whether a window belongs to a program of an administrator. Windows ignores what ordinary programs do there with the
/// mouse, and tells nobody.
pub fn is_out_of_reach(window: usize) -> bool {
    // SAFETY: Only asks.
    let own = unsafe { GetCurrentProcessId() };
    !is_elevated(own).unwrap_or(false) && is_elevated(process(handle(window))).unwrap_or(true)
}

fn is_elevated(process: u32) -> Result<bool> {
    let (mut token, mut about, mut length) = (HANDLE::default(), TOKEN_ELEVATION::default(), 0);
    // SAFETY: The structure has the size that is given, and both handles are closed again.
    unsafe {
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process)?;
        let opened = OpenProcessToken(process, TOKEN_QUERY, &mut token);
        let _ = CloseHandle(process);
        opened?;
        let (place, size) = (Some((&raw mut about).cast()), size_of::<TOKEN_ELEVATION>() as u32);
        let result = GetTokenInformation(token, TokenElevation, place, size, &mut length);
        let _ = CloseHandle(token);
        result?;
    }
    Ok(about.TokenIsElevated != 0)
}
