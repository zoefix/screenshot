//! The displays, and what is special about them.

use std::ptr;

use windows::Win32::Devices::Display::{
    DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO, DISPLAYCONFIG_DEVICE_INFO_GET_SDR_WHITE_LEVEL,
    DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, DISPLAYCONFIG_DEVICE_INFO_HEADER, DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO,
    DISPLAYCONFIG_MODE_INFO, DISPLAYCONFIG_PATH_INFO, DISPLAYCONFIG_SDR_WHITE_LEVEL, DISPLAYCONFIG_SOURCE_DEVICE_NAME,
    DisplayConfigGetDeviceInfo, GetDisplayConfigBufferSizes, QDC_ONLY_ACTIVE_PATHS, QueryDisplayConfig,
};
use windows::Win32::Foundation::{HWND, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{
    DEVMODEW, ENUM_CURRENT_SETTINGS, EnumDisplayMonitors, EnumDisplaySettingsW, GetMonitorInfoW, HDC, HMONITOR,
    MONITOR_DEFAULTTONEAREST, MONITORINFOEXW, MonitorFromWindow,
};
use windows::core::{BOOL, HSTRING};

/// What a display shows that does not say.
const USUAL_RATE: u32 = 60;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Display {
    pub handle: HMONITOR,
    /// That of the system, such as `\\.\DISPLAY1`.
    pub name: String,
    /// In pixels.
    pub size: (u32, u32),
    /// Pictures in a second.
    pub rate: u32,
}

impl Display {
    /// None if it is not connected, or switched off.
    pub fn find(name: &str) -> Option<Self> {
        let mut handles: Vec<HMONITOR> = Vec::new();
        // SAFETY: The callback only runs during the call, while the list is there.
        unsafe {
            let list = LPARAM((&raw mut handles).expose_provenance() as isize);
            let _ = EnumDisplayMonitors(None, None, Some(note), list);
        }
        handles.into_iter().filter_map(Self::new).find(|display| display.name == name)
    }

    /// The one that shows most of a window.
    pub fn of_window(window: HWND) -> Option<Self> {
        // SAFETY: Only asks. There is an answer for every window.
        Self::new(unsafe { MonitorFromWindow(window, MONITOR_DEFAULTTONEAREST) })
    }

    fn new(handle: HMONITOR) -> Option<Self> {
        let mut about = MONITORINFOEXW::default();
        about.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        let mut mode = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
        // SAFETY: Both structures have the size that they say.
        unsafe { GetMonitorInfoW(handle, (&raw mut about).cast()) }.as_bool().then_some(())?;
        let name = text(&about.szDevice);
        // SAFETY: As above.
        let _ = unsafe { EnumDisplaySettingsW(&HSTRING::from(&name), ENUM_CURRENT_SETTINGS, &mut mode) };
        // 1 means that the display does not say.
        let rate = if mode.dmDisplayFrequency > 1 { mode.dmDisplayFrequency } else { USUAL_RATE };
        let place = about.monitorInfo.rcMonitor;
        let size = ((place.right - place.left).max(1) as u32, (place.bottom - place.top).max(1) as u32);
        Some(Self { handle, name, size, rate })
    }

    /// Of a display that can show more than white: how many times as bright white is as on the one that its numbers are
    /// made for. None for all others.
    pub fn white(&self) -> Option<f32> {
        paths().iter().find(|path| source_name(path).as_deref() == Some(self.name.as_str())).and_then(white)
    }
}

unsafe extern "system" fn note(monitor: HMONITOR, _: HDC, _: *mut RECT, list: LPARAM) -> BOOL {
    // SAFETY: `find` passes a list that nobody else uses during the call.
    unsafe { (*ptr::with_exposed_provenance_mut::<Vec<HMONITOR>>(list.0 as usize)).push(monitor) };
    BOOL(1)
}

/// Until the zero at the end.
pub fn text(units: &[u16]) -> String {
    String::from_utf16_lossy(units.split(|unit| *unit == 0).next().unwrap_or_default())
}

/// How the displays are connected that are switched on.
fn paths() -> Vec<DISPLAYCONFIG_PATH_INFO> {
    let (mut path_count, mut mode_count) = (0, 0);
    // SAFETY: The arrays have the lengths that the system has asked for.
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
    }
}

fn source_name(path: &DISPLAYCONFIG_PATH_INFO) -> Option<String> {
    let mut name = DISPLAYCONFIG_SOURCE_DEVICE_NAME {
        header: DISPLAYCONFIG_DEVICE_INFO_HEADER {
            r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
            size: size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32,
            adapterId: path.sourceInfo.adapterId,
            id: path.sourceInfo.id,
        },
        ..Default::default()
    };
    // SAFETY: The header describes the structure that it is in.
    (unsafe { DisplayConfigGetDeviceInfo(&mut name.header) } == 0).then(|| text(&name.viewGdiDeviceName))
}

fn white(path: &DISPLAYCONFIG_PATH_INFO) -> Option<f32> {
    let header = |kind, size: usize| DISPLAYCONFIG_DEVICE_INFO_HEADER {
        r#type: kind,
        size: size as u32,
        adapterId: path.targetInfo.adapterId,
        id: path.targetInfo.id,
    };
    let kind = DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO;
    let mut color = DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO {
        header: header(kind, size_of::<DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO>()),
        ..Default::default()
    };
    let kind = DISPLAYCONFIG_DEVICE_INFO_GET_SDR_WHITE_LEVEL;
    let mut level = DISPLAYCONFIG_SDR_WHITE_LEVEL {
        header: header(kind, size_of::<DISPLAYCONFIG_SDR_WHITE_LEVEL>()),
        ..Default::default()
    };
    // SAFETY: Each header describes the structure that it is in. The second bit says that it is switched on.
    unsafe {
        let is_on = DisplayConfigGetDeviceInfo(&mut color.header) == 0 && color.Anonymous.value & 2 != 0;
        (is_on && DisplayConfigGetDeviceInfo(&mut level.header) == 0 && level.SDRWhiteLevel > 0)
            .then(|| level.SDRWhiteLevel as f32 / 1000.0)
    }
}
