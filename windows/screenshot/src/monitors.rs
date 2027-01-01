//! The monitors, and the windows on them.

use std::mem::size_of;

use windows::Win32::Devices::Display::{
    DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO, DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
    DISPLAYCONFIG_DEVICE_INFO_HEADER, DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO, DISPLAYCONFIG_MODE_INFO,
    DISPLAYCONFIG_PATH_INFO, DISPLAYCONFIG_SOURCE_DEVICE_NAME, DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes,
    QDC_ONLY_ACTIVE_PATHS, QueryDisplayConfig,
};
use windows::Win32::Foundation::{HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Dwm::{DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS, DwmGetWindowAttribute};
use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFOEXW};
use windows::Win32::System::Threading::GetCurrentProcessId;
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GUITHREADINFO, GWL_EXSTYLE, GetClassNameW, GetCursorPos, GetForegroundWindow, GetGUIThreadInfo,
    GetWindowDisplayAffinity, GetWindowLongPtrW, GetWindowThreadProcessId, IsIconic, IsWindowVisible, SetCursorPos,
    WDA_EXCLUDEFROMCAPTURE, WS_EX_TRANSPARENT,
};
use windows::core::BOOL;

use crate::geometry::{Area, Point, Size};

#[derive(Debug, Clone)]
pub struct Monitor {
    pub handle: HMONITOR,
    /// What the system calls it, such as `\\.\DISPLAY1`.
    pub name: String,
    /// Where it lies on the desktop, in pixels.
    pub place: Area,
    /// Without the taskbar, in the pixels of the monitor.
    pub work: Area,
    /// Pixels per point.
    pub scale: f32,
    pub shows_hdr: bool,
}

impl Monitor {
    pub fn size(&self) -> Size {
        self.place.size()
    }

    /// All of it, in its own pixels.
    pub fn bounds(&self) -> Area {
        Area::new(Point::default(), self.size())
    }
}

fn area(rect: RECT) -> Area {
    Area { left: rect.left, top: rect.top, right: rect.right, bottom: rect.bottom }
}

pub fn all() -> Vec<Monitor> {
    let bright = names_with_hdr();
    let mut handles: Vec<HMONITOR> = Vec::new();
    // SAFETY: The callback only runs during the call, while the list is there.
    unsafe {
        let _ = EnumDisplayMonitors(
            None,
            None,
            Some(note_monitor),
            LPARAM((&raw mut handles).expose_provenance() as isize),
        );
    }
    handles
        .into_iter()
        .filter_map(|handle| {
            let mut info = MONITORINFOEXW::default();
            info.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
            let (mut across, mut down) = (96, 96);
            // SAFETY: The structure has the size it says.
            unsafe {
                if !GetMonitorInfoW(handle, (&raw mut info).cast()).as_bool() {
                    return None;
                }
                let _ = GetDpiForMonitor(handle, MDT_EFFECTIVE_DPI, &mut across, &mut down);
            }
            let place = area(info.monitorInfo.rcMonitor);
            let end = info.szDevice.iter().position(|&unit| unit == 0).unwrap_or(info.szDevice.len());
            Some(Monitor {
                handle,
                name: String::from_utf16_lossy(&info.szDevice[..end]),
                place,
                work: area(info.monitorInfo.rcWork).moved(-place.left, -place.top),
                scale: across as f32 / 96.0,
                shows_hdr: bright.contains(&info.szDevice),
            })
        })
        .collect()
}

unsafe extern "system" fn note_monitor(monitor: HMONITOR, _: HDC, _: *mut RECT, list: LPARAM) -> BOOL {
    // SAFETY: `all` passes a list that nobody else uses during the call.
    unsafe { (*std::ptr::with_exposed_provenance_mut::<Vec<HMONITOR>>(list.0 as usize)).push(monitor) };
    BOOL(1)
}

/// The names of the monitors that show more than ordinary white right now.
fn names_with_hdr() -> Vec<[u16; 32]> {
    let (mut path_count, mut mode_count) = (0, 0);
    // SAFETY: The arrays have the lengths that the system asked for, and each header describes the structure it is in.
    unsafe {
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut path_count, &mut mode_count).0 != 0 {
            return Vec::new();
        }
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); path_count as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); mode_count as usize];
        let (path_list, mode_list) = (paths.as_mut_ptr(), modes.as_mut_ptr());
        let found =
            QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut path_count, path_list, &mut mode_count, mode_list, None);
        paths.truncate(if found.0 == 0 { path_count as usize } else { 0 });
        paths
            .iter()
            .filter_map(|path| {
                let header = |kind, size: usize, adapter, id| DISPLAYCONFIG_DEVICE_INFO_HEADER {
                    r#type: kind,
                    size: size as u32,
                    adapterId: adapter,
                    id,
                };
                let (target, source) = (path.targetInfo, path.sourceInfo);
                let kind = DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO;
                let size = size_of::<DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO>();
                let mut color = DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO {
                    header: header(kind, size, target.adapterId, target.id),
                    ..Default::default()
                };
                let kind = DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME;
                let size = size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>();
                let mut source = DISPLAYCONFIG_SOURCE_DEVICE_NAME {
                    header: header(kind, size, source.adapterId, source.id),
                    ..Default::default()
                };
                // The second bit says that it is switched on.
                let is_on = DisplayConfigGetDeviceInfo(&mut color.header) == 0 && color.Anonymous.value & 2 != 0;
                (is_on && DisplayConfigGetDeviceInfo(&mut source.header) == 0).then_some(source.viewGdiDeviceName)
            })
            .collect()
    }
}

/// The window in front, and the one that gets the keys: the same, something in it, or none.
pub fn keyboard() -> (HWND, HWND) {
    let mut about = GUITHREADINFO { cbSize: size_of::<GUITHREADINFO>() as u32, ..Default::default() };
    // SAFETY: Only asks, and the structure has the size it says.
    unsafe {
        let _ = GetGUIThreadInfo(0, &mut about);
        (GetForegroundWindow(), about.hwndFocus)
    }
}

/// Where the pointer is on the desktop.
pub fn pointer() -> Point {
    let mut position = POINT::default();
    // SAFETY: Only fills in the position.
    let _ = unsafe { GetCursorPos(&mut position) };
    Point::new(position.x, position.y)
}

pub fn set_pointer(at: Point) {
    // SAFETY: Moves the pointer and nothing else.
    let _ = unsafe { SetCursorPos(at.x, at.y) };
}

/// What kind of window it is, in the words of the program that it belongs to.
pub fn class(window: HWND) -> String {
    let mut name = [0; 64];
    // SAFETY: Only fills in the name.
    let length = unsafe { GetClassNameW(window, &mut name) };
    String::from_utf16_lossy(&name[..usize::try_from(length).unwrap_or(0)])
}

/// A window that can be seen.
#[derive(Debug, Clone, Copy)]
pub struct Window {
    pub handle: HWND,
    /// On the desktop, without the invisible border that is only there to be grabbed.
    pub place: Area,
}

/// All windows that can be seen, the one in front first.
pub fn windows() -> Vec<Window> {
    let mut windows: Vec<Window> = Vec::new();
    // SAFETY: As with the monitors.
    unsafe {
        let _ = EnumWindows(Some(note_window), LPARAM((&raw mut windows).expose_provenance() as isize));
    }
    windows
}

/// Whether no capture shows a window.
fn is_secret(window: HWND) -> bool {
    let mut affinity = 0;
    // SAFETY: Only fills in the number.
    let is_known = unsafe { GetWindowDisplayAffinity(window, &mut affinity).is_ok() };
    is_known && affinity == WDA_EXCLUDEFROMCAPTURE.0
}

unsafe extern "system" fn note_window(window: HWND, list: LPARAM) -> BOOL {
    // SAFETY: `windows` passes a list that nobody else uses during the call, and the buffers have the sizes given.
    unsafe {
        let mut process = 0;
        GetWindowThreadProcessId(window, Some(&mut process));
        let mut cloaked = 0_u32;
        let _ = DwmGetWindowAttribute(window, DWMWA_CLOAKED, (&raw mut cloaked).cast(), size_of::<u32>() as u32);
        let is_click_through = GetWindowLongPtrW(window, GWL_EXSTYLE) as u32 & WS_EX_TRANSPARENT.0 != 0;
        // The desktop is a window, too, as large as all monitors together.
        let is_desktop = matches!(class(window).as_str(), "Progman" | "WorkerW");
        if process == GetCurrentProcessId()
            || cloaked != 0
            || is_desktop
            // Nobody finds it in the picture, such as the settings of this app.
            || is_secret(window)
            || is_click_through
            || !IsWindowVisible(window).as_bool()
            || IsIconic(window).as_bool()
        {
            return BOOL(1);
        }
        let mut frame = RECT::default();
        let size = size_of::<RECT>() as u32;
        if DwmGetWindowAttribute(window, DWMWA_EXTENDED_FRAME_BOUNDS, (&raw mut frame).cast(), size).is_ok() {
            let place = area(frame);
            if place.width() > 1 && place.height() > 1 {
                let window = Window { handle: window, place };
                (*std::ptr::with_exposed_provenance_mut::<Vec<Window>>(list.0 as usize)).push(window);
            }
        }
        BOOL(1)
    }
}
