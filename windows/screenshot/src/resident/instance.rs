//! There is only one of this program for each user. Another one tells the first what it was started for, and ends.

use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, LPARAM, WPARAM};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::{
    AllowSetForegroundWindow, FindWindowW, GetWindowThreadProcessId, PostMessageW, RegisterWindowMessageW,
};
use windows::core::w;

use crate::app::CLASS;
use crate::commands::Command;

/// Whether another one of this program is open already. The answer stays right for as long as this process lives.
pub fn is_second() -> bool {
    // SAFETY: The handle is kept until the process ends, which gives the name free again.
    unsafe {
        CreateMutexW(None, false, w!(r"Local\io.github.zoefix.screenshot")).is_ok()
            && GetLastError() == ERROR_ALREADY_EXISTS
    }
}

/// The message that carries a command, with its number.
pub fn message() -> u32 {
    // SAFETY: Only registers a name.
    unsafe { RegisterWindowMessageW(w!("io.github.zoefix.screenshot.command")) }
}

/// `parameter` comes along with the command, and is 0 for everything that the user wants.
pub fn hand_over(command: Command, parameter: isize) {
    // SAFETY: Only posts a message without pointers to the window of the first one, which may come to the front.
    unsafe {
        if let Ok(window) = FindWindowW(CLASS, w!("Screenshot")) {
            let mut process = 0;
            GetWindowThreadProcessId(window, Some(&mut process));
            let _ = AllowSetForegroundWindow(process);
            let _ = PostMessageW(Some(window), message(), WPARAM(command.number()), LPARAM(parameter));
        }
    }
}
