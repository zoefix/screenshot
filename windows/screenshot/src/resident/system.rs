//! How the user has set up Windows.

use windows::UI::ViewManagement::{UIColorType, UISettings};
use windows::Win32::Foundation::{ERROR_SUCCESS, TRUE};
use windows::Win32::Globalization::GetUserDefaultGeoName;
use windows::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW, SetDefaultDllDirectories,
};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::UI::Accessibility::{HCF_HIGHCONTRASTON, HIGHCONTRASTW};
use windows::Win32::UI::WindowsAndMessaging::{
    SPI_GETCLIENTAREAANIMATION, SPI_GETHIGHCONTRAST, SPI_GETSCREENREADER, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS,
    SystemParametersInfoW,
};
use windows::core::{BOOL, PCSTR, w};

use crate::contrast::Contrast;

/// Libraries that are loaded later come from the system's folder, too, and not from wherever the program is.
pub fn limit_libraries() {
    // SAFETY: Only sets where to look.
    unsafe {
        let _ = SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32);
    }
}

/// Menus follow the user's choice of light or dark. There is no documented way for a program without XAML, but this one has
/// been the same since 2019, and without it menus are just light.
pub fn use_dark_menus() {
    const SET_PREFERRED_APP_MODE: usize = 135;
    const ALLOW_DARK: i32 = 1;
    // SAFETY: Both functions exist under this number since Windows 10 1903, which is older than what this program runs on.
    unsafe {
        let Ok(library) = LoadLibraryExW(w!("uxtheme.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32) else { return };
        let number = PCSTR(std::ptr::without_provenance(SET_PREFERRED_APP_MODE));
        if let Some(function) = GetProcAddress(library, number) {
            let set: extern "system" fn(i32) -> i32 = std::mem::transmute(function);
            set(ALLOW_DARK);
        }
    }
}

/// The color of the most important button, as red, green and blue.
pub fn accent() -> [u8; 3] {
    if Contrast::current() == Contrast::High {
        return [255; 3];
    }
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

/// How well the user wants to have everything told apart.
pub fn wanted_contrast() -> Contrast {
    let mut about = HIGHCONTRASTW { cbSize: size_of::<HIGHCONTRASTW>() as u32, ..Default::default() };
    let (size, place) = (about.cbSize, Some((&raw mut about).cast()));
    // SAFETY: The structure has the size it says.
    let result =
        unsafe { SystemParametersInfoW(SPI_GETHIGHCONTRAST, size, place, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) };
    if result.is_ok() && about.dwFlags.contains(HCF_HIGHCONTRASTON) {
        return Contrast::High;
    }
    let shines = UISettings::new().and_then(|settings| settings.AdvancedEffectsEnabled());
    if shines.unwrap_or(true) { Contrast::Usual } else { Contrast::Solid }
}

/// Whether a program reads the screen to the user.
pub fn is_listening() -> bool {
    let mut is_listening = BOOL(0);
    let (place, flags) = (Some((&raw mut is_listening).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
    // SAFETY: The system writes a BOOL.
    unsafe { SystemParametersInfoW(SPI_GETSCREENREADER, 0, place, flags).is_ok() && is_listening.as_bool() }
}

/// Where the user lives, as two letters such as `TW`. Empty when nobody knows.
pub fn country() -> String {
    let mut name = [0; 8];
    // SAFETY: Only fills in the name.
    let length = unsafe { GetUserDefaultGeoName(&mut name) };
    // It counts the zero at the end.
    String::from_utf16_lossy(&name[..usize::try_from(length).unwrap_or(0).saturating_sub(1)])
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
