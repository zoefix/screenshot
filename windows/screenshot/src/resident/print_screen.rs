//! Windows opens the Snipping Tool with Print Screen, and no other program gets the key as long as it does. Whoever lets this
//! app have the key gets the old setting back afterwards.

use screenshot_settings::{Settings, key};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_DWORD, RRF_RT_REG_DWORD, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
};
use windows::core::{PCWSTR, w};

const PLACE: PCWSTR = w!(r"Control Panel\Keyboard");
const NAME: PCWSTR = w!("PrintScreenKeyForSnippingEnabled");
/// Windows 10 and the first Windows 11 do not know it.
const NOTHING: i64 = -1;

/// What Windows does with the key: nothing for 0, and -1 where it does not know this setting.
pub fn read() -> i64 {
    let (mut value, mut size) = (0_u32, size_of::<u32>() as u32);
    // SAFETY: The size is that of the value.
    let result = unsafe {
        let place = Some((&raw mut value).cast());
        RegGetValueW(HKEY_CURRENT_USER, PLACE, NAME, RRF_RT_REG_DWORD, None, place, Some(&mut size))
    };
    if result == ERROR_SUCCESS { value.into() } else { NOTHING }
}

fn write(value: i64) {
    // SAFETY: The size is that of the value.
    unsafe {
        let _ = match u32::try_from(value) {
            Ok(value) => {
                let size = size_of::<u32>() as u32;
                RegSetKeyValueW(HKEY_CURRENT_USER, PLACE, NAME, REG_DWORD.0, Some((&raw const value).cast()), size)
            }
            Err(_) => RegDeleteKeyValueW(HKEY_CURRENT_USER, PLACE, NAME),
        };
    }
}

/// Returns whether Windows had the key until now. It only lets go of it a moment later.
pub fn claim(settings: &mut Settings) -> bool {
    let current = read();
    if current == 0 {
        return false;
    }
    if settings.get(&key::PRINT_SCREEN_BEFORE).is_none() {
        settings.set(&key::PRINT_SCREEN_BEFORE, Some(current));
    }
    write(0);
    true
}

pub fn give_back(settings: &mut Settings) {
    if let Some(before) = settings.get(&key::PRINT_SCREEN_BEFORE) {
        // Whoever has changed it meanwhile meant it.
        if read() == 0 {
            write(before);
        }
        settings.set(&key::PRINT_SCREEN_BEFORE, None);
    }
}
