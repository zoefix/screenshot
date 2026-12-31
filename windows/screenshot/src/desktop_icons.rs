//! Takes the icons off the desktop for the moment of a capture.

use windows::Win32::Foundation::{HWND, LPARAM};
use windows::Win32::Graphics::Dwm::DwmFlush;
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowExW, IsWindowVisible, SW_HIDE, SW_SHOWNA, ShowWindow,
};
use windows::core::{BOOL, w};

/// Shows them again when it goes, whatever has happened.
#[derive(Debug)]
pub struct HiddenIcons(HWND);

impl HiddenIcons {
    /// None if there are none to be seen.
    pub fn new() -> Option<Self> {
        let list = find()?;
        // SAFETY: Only hides the window that has the icons.
        unsafe {
            if !IsWindowVisible(list).as_bool() {
                return None;
            }
            let _ = ShowWindow(list, SW_HIDE);
            // Two frames later they are gone from the screen for sure.
            let _ = DwmFlush();
            let _ = DwmFlush();
        }
        Some(Self(list))
    }

    /// For the check, which has to know that nothing stays the way it should not.
    pub fn are_hidden() -> bool {
        // SAFETY: Only asks.
        find().is_some_and(|list| unsafe { !IsWindowVisible(list).as_bool() })
    }
}

/// The window with the icons.
fn find() -> Option<HWND> {
    let mut list = HWND::default();
    // SAFETY: The callback only runs during the call, while the place for the result is there.
    unsafe {
        let _ = EnumWindows(Some(look_into), LPARAM((&raw mut list).expose_provenance() as isize));
    }
    Some(list).filter(|list| !list.is_invalid())
}

impl Drop for HiddenIcons {
    fn drop(&mut self) {
        // SAFETY: If the window is gone, a new one shows the icons already.
        unsafe {
            let _ = ShowWindow(self.0, SW_SHOWNA);
        }
    }
}

unsafe extern "system" fn look_into(window: HWND, place: LPARAM) -> BOOL {
    // SAFETY: `new` passes a place that nobody else uses during the call.
    unsafe {
        let view = FindWindowExW(Some(window), None, w!("SHELLDLL_DefView"), None).unwrap_or_default();
        let list = FindWindowExW(Some(view), None, w!("SysListView32"), None).unwrap_or_default();
        if view.is_invalid() || list.is_invalid() {
            return BOOL(1);
        }
        *std::ptr::with_exposed_provenance_mut::<HWND>(place.0 as usize) = list;
        BOOL(0)
    }
}
