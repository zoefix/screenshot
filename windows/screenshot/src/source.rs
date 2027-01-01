//! Which program a window belongs to, for names of files and folders, and for the history.

use std::path::Path;

use screenshot_output::Source;
use windows::Win32::Foundation::{CloseHandle, ERROR_SUCCESS, HANDLE, HWND};
use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
use windows::Win32::Storage::Packaging::Appx::GetPackageFamilyName;
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GWL_EXSTYLE, GetWindowLongPtrW, GetWindowTextW, GetWindowThreadProcessId, WS_EX_LAYERED,
};
use windows::core::{HSTRING, PCWSTR, PWSTR, w};

use crate::geometry::Area;
use crate::history::{Pane, visible};
use crate::monitors::Window;

/// Apps from the store share this program, which has no name of its own.
const FRAME_HOST: &str = "ApplicationFrameHost";

pub fn of(window: HWND) -> Source {
    let title = title(window);
    let process = Process::of(window);
    let path = process.as_ref().and_then(Process::path);
    let app = if is_frame(path.as_deref()) {
        title.clone()
    } else {
        path.as_deref().and_then(|path| description(path).or_else(|| Some(stem(path)?.to_owned())))
    };
    Source { app, window: title, program: identifier(window) }
}

/// The identifiers of all programs that can be seen in an area, each of them once, and the one that shows most first.
/// `windows` are those on the desktop, the one in front first.
pub fn programs_in(area: Area, windows: &[Window]) -> Vec<String> {
    let pane = |window: &Window| {
        // SAFETY: Only asks. The window may be gone by now, and then it has no style.
        let style = unsafe { GetWindowLongPtrW(window.handle, GWL_EXSTYLE) } as u32;
        Pane { place: window.place, is_clear: style & WS_EX_LAYERED.0 != 0 }
    };
    let panes: Vec<Pane> = windows.iter().map(pane).collect();
    let mut programs: Vec<String> = Vec::new();
    for program in visible(area, &panes).into_iter().filter_map(|index| identifier(windows[index].handle)) {
        if !programs.contains(&program) {
            programs.push(program);
        }
    }
    programs
}

/// What a program is called for the list of those whose captures are not kept. It stays the same with every version: the
/// package family of a packaged app, and otherwise the file name of the program in lower case.
fn identifier(window: HWND) -> Option<String> {
    let process = Process::of(window)?;
    let path = process.path();
    if is_frame(path.as_deref()) {
        // The app itself lies within the frame that the system has drawn for it.
        // SAFETY: Only looks for a window.
        let inner = unsafe { FindWindowExW(Some(window), None, w!("Windows.UI.Core.CoreWindow"), PCWSTR::null()) };
        return Process::of(inner.ok()?)?.family();
    }
    process.family().or_else(|| Some(Path::new(&path?).file_name()?.to_str()?.to_lowercase()))
}

fn stem(path: &str) -> Option<&str> {
    Path::new(path).file_stem()?.to_str()
}

fn is_frame(path: Option<&str>) -> bool {
    path.and_then(stem) == Some(FRAME_HOST)
}

/// The one that a window belongs to, as far as everybody may look at it.
struct Process(HANDLE);

impl Process {
    fn of(window: HWND) -> Option<Self> {
        let mut process = 0;
        // SAFETY: The handle is closed when this is dropped.
        unsafe {
            GetWindowThreadProcessId(window, Some(&mut process));
            OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process).ok().map(Self)
        }
    }

    fn path(&self) -> Option<String> {
        let (mut path, mut length) = ([0; 1024], 1024);
        // SAFETY: The length is that of the place for the path.
        unsafe {
            QueryFullProcessImageNameW(self.0, PROCESS_NAME_WIN32, PWSTR(path.as_mut_ptr()), &mut length).ok()?;
        }
        String::from_utf16(path.get(..length as usize)?).ok()
    }

    /// Nothing for a program that is not packaged.
    fn family(&self) -> Option<String> {
        let (mut name, mut length) = ([0; 256], 256);
        // SAFETY: The length is that of the place for the name.
        let result = unsafe { GetPackageFamilyName(self.0, &mut length, Some(PWSTR(name.as_mut_ptr()))) };
        // It counts the zero at the end.
        let name = name.get(..(length as usize).saturating_sub(1)).filter(|_| result == ERROR_SUCCESS)?;
        String::from_utf16(name).ok().filter(|name| !name.is_empty())
    }
}

impl Drop for Process {
    fn drop(&mut self) {
        // SAFETY: The handle belongs to this object.
        let _ = unsafe { CloseHandle(self.0) };
    }
}

fn title(window: HWND) -> Option<String> {
    let mut title = [0; 256];
    // SAFETY: Only fills in the title.
    let length = unsafe { GetWindowTextW(window, &mut title) };
    let title = String::from_utf16_lossy(&title[..usize::try_from(length).unwrap_or(0)]);
    Some(title).filter(|title| !title.trim().is_empty())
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

#[cfg(test)]
mod tests {
    use windows::Win32::System::Threading::GetCurrentProcess;

    use super::*;

    #[test]
    fn a_program_without_a_package_is_known_by_its_file() {
        // SAFETY: Closing the handle that stands for this process does nothing.
        let own = Process(unsafe { GetCurrentProcess() });
        assert_eq!(own.family(), None);
        let path = own.path().unwrap();
        assert_eq!(std::env::current_exe().unwrap().file_name(), Path::new(&path).file_name());
        assert!(!is_frame(Some(&path)) && is_frame(Some(r"C:\Windows\System32\ApplicationFrameHost.exe")));
    }
}
