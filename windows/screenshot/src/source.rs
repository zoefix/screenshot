//! Which program a window belongs to, for names of files and folders.

use std::path::Path;

use screenshot_output::Source;
use windows::Win32::Foundation::{CloseHandle, HWND};
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::WindowsAndMessaging::{GetWindowTextW, GetWindowThreadProcessId};
use windows::core::{HSTRING, PWSTR, w};

/// Apps from the store share this program, which has no name of its own.
const FRAME_HOST: &str = "ApplicationFrameHost";

pub fn of(window: HWND) -> Source {
    let title = title(window);
    let path = path(window);
    let stem = path.as_deref().and_then(|path| Path::new(path).file_stem()?.to_str());
    let app = if stem == Some(FRAME_HOST) {
        title.clone()
    } else {
        path.as_deref().and_then(description).or_else(|| stem.map(str::to_owned))
    };
    Source { app, window: title, program: None }
}

fn title(window: HWND) -> Option<String> {
    let mut title = [0; 256];
    // SAFETY: Only fills in the title.
    let length = unsafe { GetWindowTextW(window, &mut title) };
    let title = String::from_utf16_lossy(&title[..usize::try_from(length).unwrap_or(0)]);
    Some(title).filter(|title| !title.trim().is_empty())
}

fn path(window: HWND) -> Option<String> {
    let (mut process, mut path, mut length) = (0, [0; 1024], 1024);
    // SAFETY: The length is that of the place for the path, and the handle is closed afterwards.
    unsafe {
        GetWindowThreadProcessId(window, Some(&mut process));
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process).ok()?;
        let result = QueryFullProcessImageNameW(handle, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &mut length);
        let _ = CloseHandle(handle);
        result.ok()?;
    }
    String::from_utf16(&path[..length as usize]).ok()
}

/// What the program calls itself, such as "Google Chrome" instead of "chrome".
fn description(path: &str) -> Option<String> {
    let path = HSTRING::from(path);
    // SAFETY: The block has the size that the system asked for. What it points out lies within the block, and the length is
    // checked against the room that is left.
    unsafe {
        let size = GetFileVersionInfoSizeW(&path, None);
        if size == 0 || size > 1 << 20 {
            return None;
        }
        let mut block = vec![0_u8; size as usize];
        GetFileVersionInfoW(&path, None, size, block.as_mut_ptr().cast()).ok()?;
        let (mut place, mut length) = (std::ptr::null_mut(), 0);
        let about = block.as_ptr().cast();
        let _ = VerQueryValueW(about, w!(r"\VarFileInfo\Translation"), &mut place, &mut length).as_bool();
        if place.is_null() || length < 4 {
            return None;
        }
        let [language, page] = place.cast::<[u16; 2]>().read_unaligned();
        let name = HSTRING::from(format!(r"\StringFileInfo\{language:04x}{page:04x}\FileDescription"));
        let (mut place, mut length) = (std::ptr::null_mut(), 0);
        if !VerQueryValueW(about, &name, &mut place, &mut length).as_bool() || place.is_null() {
            return None;
        }
        let units: Vec<u16> =
            (0..length as usize).map(|index| place.cast::<u16>().add(index).read_unaligned()).collect();
        let name = String::from_utf16_lossy(&units);
        Some(name.trim_matches(['\0', ' ']).to_owned()).filter(|name| !name.is_empty())
    }
}
