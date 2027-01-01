//! Whether the app starts when the user signs in.

use windows::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegDeleteKeyValueW, RegSetKeyValueW};
use windows::core::{HSTRING, PCWSTR, w};

const PLACE: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const NAME: PCWSTR = w!("Screenshot");

pub fn set(is_wanted: bool) {
    let Ok(program) = std::env::current_exe() else { return };
    // SAFETY: The text is terminated, and its size counts bytes.
    unsafe {
        let _ = if is_wanted {
            let line = HSTRING::from(format!("\"{}\" --at-login", program.display()));
            let size = (line.len() as u32 + 1) * 2;
            RegSetKeyValueW(HKEY_CURRENT_USER, PLACE, NAME, REG_SZ.0, Some(line.as_ptr().cast()), size)
        } else {
            RegDeleteKeyValueW(HKEY_CURRENT_USER, PLACE, NAME)
        };
    }
}
