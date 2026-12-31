//! Talks to the display configuration of Windows.

use windows::Win32::Devices::Display::{
    DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME, DISPLAYCONFIG_DEVICE_INFO_HEADER,
    DISPLAYCONFIG_DEVICE_INFO_SET_ADVANCED_COLOR_STATE, DISPLAYCONFIG_DEVICE_INFO_TYPE, DISPLAYCONFIG_MODE_INFO,
    DISPLAYCONFIG_PATH_INFO, DISPLAYCONFIG_SET_ADVANCED_COLOR_STATE, DISPLAYCONFIG_SOURCE_DEVICE_NAME,
    DisplayConfigGetDeviceInfo, DisplayConfigSetDeviceInfo, GetDisplayConfigBufferSizes, QDC_ONLY_ACTIVE_PATHS,
    QueryDisplayConfig, SDC_APPLY, SDC_TOPOLOGY_EXTEND, SetDisplayConfig,
};
use windows::Win32::Graphics::Gdi::{
    CDS_NORESET, CDS_UPDATEREGISTRY, ChangeDisplaySettingsExW, DEVMODEW, DM_PELSHEIGHT, DM_PELSWIDTH, DM_POSITION,
    ENUM_CURRENT_SETTINGS, EnumDisplaySettingsW,
};
use windows::core::PCWSTR;

/// The scales that the settings offer. The system stores the distance from the one it recommends.
const SCALES: [u32; 12] = [100, 125, 150, 175, 200, 225, 250, 300, 350, 400, 450, 500];

/// Not documented, but what the settings themselves use.
#[repr(C)]
#[derive(Default)]
struct ScaleRange {
    header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
    lowest: i32,
    current: i32,
    highest: i32,
}

#[repr(C)]
struct NewScale {
    header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
    relative: i32,
}

struct Wish {
    width: u32,
    height: u32,
    scale: u32,
    is_hdr: bool,
}

fn parse(word: &str) -> Option<Wish> {
    let (word, is_hdr) = word.strip_suffix("+hdr").map_or((word, false), |word| (word, true));
    let (size, scale) = word.split_once('@')?;
    let (width, height) = size.split_once('x')?;
    Some(Wish { width: width.parse().ok()?, height: height.parse().ok()?, scale: scale.parse().ok()?, is_hdr })
}

fn paths() -> Vec<DISPLAYCONFIG_PATH_INFO> {
    let (mut path_count, mut mode_count) = (0, 0);
    // SAFETY: The arrays have the lengths that the system asked for.
    unsafe {
        let _ = GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut path_count, &mut mode_count);
        let mut paths = vec![DISPLAYCONFIG_PATH_INFO::default(); path_count as usize];
        let mut modes = vec![DISPLAYCONFIG_MODE_INFO::default(); mode_count as usize];
        let _ = QueryDisplayConfig(
            QDC_ONLY_ACTIVE_PATHS,
            &mut path_count,
            paths.as_mut_ptr(),
            &mut mode_count,
            modes.as_mut_ptr(),
            None,
        );
        paths.truncate(path_count as usize);
        paths
    }
}

/// What the arguments ask for.
pub fn arrange() {
    let wishes: Vec<Wish> = std::env::args().skip(1).filter_map(|word| parse(&word)).collect();
    // SAFETY: Every structure has the size that its header says.
    unsafe {
        println!("extend: {}", SetDisplayConfig(None, None, SDC_APPLY | SDC_TOPOLOGY_EXTEND));
        std::thread::sleep(std::time::Duration::from_secs(2));
        let mut left = 0;
        for (path, wish) in paths().iter().zip(&wishes) {
            let header = DISPLAYCONFIG_DEVICE_INFO_HEADER {
                r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
                size: size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32,
                adapterId: path.sourceInfo.adapterId,
                id: path.sourceInfo.id,
            };
            let mut name = DISPLAYCONFIG_SOURCE_DEVICE_NAME { header, ..Default::default() };
            DisplayConfigGetDeviceInfo(&mut name.header);
            let device = PCWSTR(name.viewGdiDeviceName.as_ptr());
            let mut mode = DEVMODEW { dmSize: size_of::<DEVMODEW>() as u16, ..Default::default() };
            let _ = EnumDisplaySettingsW(device, ENUM_CURRENT_SETTINGS, &mut mode);
            mode.dmFields = DM_PELSWIDTH | DM_PELSHEIGHT | DM_POSITION;
            mode.dmPelsWidth = wish.width;
            mode.dmPelsHeight = wish.height;
            mode.Anonymous1.Anonymous2.dmPosition.x = left;
            mode.Anonymous1.Anonymous2.dmPosition.y = 0;
            let result = ChangeDisplaySettingsExW(device, Some(&mode), None, CDS_UPDATEREGISTRY | CDS_NORESET, None);
            println!("{} {}x{} at {left}: {}", device.display(), wish.width, wish.height, result.0);
            left += wish.width as i32;
        }
        println!("apply: {}", ChangeDisplaySettingsExW(None, None, None, Default::default(), None).0);
        std::thread::sleep(std::time::Duration::from_secs(2));

        for (path, wish) in paths().iter().zip(&wishes) {
            let header = |kind, size, id| DISPLAYCONFIG_DEVICE_INFO_HEADER {
                r#type: DISPLAYCONFIG_DEVICE_INFO_TYPE(kind),
                size: size as u32,
                adapterId: path.sourceInfo.adapterId,
                id,
            };
            let source = path.sourceInfo.id;
            let mut range = ScaleRange { header: header(-3, size_of::<ScaleRange>(), source), ..Default::default() };
            let found = DisplayConfigGetDeviceInfo(&mut range.header);
            let wanted = SCALES.iter().position(|&scale| scale == wish.scale).unwrap_or(0) as i32;
            // The lowest scale is always 100 percent.
            let relative = range.lowest + wanted;
            let scale = NewScale { header: header(-4, size_of::<NewScale>(), source), relative };
            let set = DisplayConfigSetDeviceInfo(&scale.header);
            println!("scale {}: range {found} ({} to {}), set {set}", wish.scale, range.lowest, range.highest);
            if wish.is_hdr {
                let header = DISPLAYCONFIG_DEVICE_INFO_HEADER {
                    r#type: DISPLAYCONFIG_DEVICE_INFO_SET_ADVANCED_COLOR_STATE,
                    size: size_of::<DISPLAYCONFIG_SET_ADVANCED_COLOR_STATE>() as u32,
                    adapterId: path.targetInfo.adapterId,
                    id: path.targetInfo.id,
                };
                let mut color = DISPLAYCONFIG_SET_ADVANCED_COLOR_STATE { header, ..Default::default() };
                color.Anonymous.value = 1;
                println!("hdr: {}", DisplayConfigSetDeviceInfo(&color.header));
            }
        }
        std::thread::sleep(std::time::Duration::from_secs(2));
    }
}
