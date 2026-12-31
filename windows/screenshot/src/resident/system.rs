//! How the user has set up Windows.

use windows::UI::ViewManagement::{UIColorType, UISettings};
use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, ERROR_SUCCESS, GetLastError, TRUE};
use windows::Win32::System::LibraryLoader::{LOAD_LIBRARY_SEARCH_SYSTEM32, SetDefaultDllDirectories};
use windows::Win32::System::Memory::{HeapOptimizeResources, HeapSetInformation};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::System::SystemServices::HEAP_OPTIMIZE_RESOURCES_INFORMATION;
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::{
    SPI_GETCLIENTAREAANIMATION, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW,
};
use windows::core::{BOOL, w};

/// Libraries that are loaded later come from the system's folder, too, and not from wherever the program is.
pub fn limit_libraries() {
    // SAFETY: Only sets where to look.
    unsafe {
        let _ = SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32);
    }
}

/// Gives back the memory that is only kept in case it is needed again soon. That is what the system offers to programs
/// that wait for most of the day.
pub fn save_memory() {
    let wish = HEAP_OPTIMIZE_RESOURCES_INFORMATION { Version: 1, Flags: 0 };
    let size = size_of_val(&wish);
    // SAFETY: Without a heap it goes for all of them, and the structure has the size that is given.
    unsafe {
        let _ = HeapSetInformation(None, HeapOptimizeResources, Some((&raw const wish).cast()), size);
    }
}

/// Whether another one of this program is open already. The answer stays right for as long as this process lives.
pub fn is_second() -> bool {
    // SAFETY: The handle is kept until the process ends, which gives the name free again.
    unsafe {
        CreateMutexW(None, false, w!(r"Local\io.github.zoefix.screenshot")).is_ok()
            && GetLastError() == ERROR_ALREADY_EXISTS
    }
}

/// The color of the most important button, as red, green and blue.
pub fn accent() -> [u8; 3] {
    let color = UISettings::new().and_then(|settings| settings.GetColorValue(UIColorType::Accent));
    color.map_or([0, 120, 212], |color| [color.R, color.G, color.B])
}

/// Whether nothing should move that does not have to.
pub fn is_calm() -> bool {
    let mut moves = TRUE;
    // SAFETY: The system writes a BOOL.
    let result = unsafe {
        SystemParametersInfoW(
            SPI_GETCLIENTAREAANIMATION,
            0,
            Some((&raw mut moves).cast()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
    };
    result.is_ok() && moves == BOOL(0)
}

pub fn has_light_taskbar() -> bool {
    let (mut value, mut size) = (0_u32, size_of::<u32>() as u32);
    // SAFETY: The size is that of the value.
    let result = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("SystemUsesLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some((&raw mut value).cast()),
            Some(&mut size),
        )
    };
    result == ERROR_SUCCESS && value != 0
}
