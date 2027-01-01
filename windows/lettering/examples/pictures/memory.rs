//! How much memory the process that translates has asked for at most.

use std::path::Path;

/// In MB. None when nobody knows.
#[cfg(windows)]
pub fn most_of_child(program: &Path) -> Option<f64> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};

    let process = child(program.file_name()?.to_str()?)?;
    let size = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    let mut counters = PROCESS_MEMORY_COUNTERS { cb: size, ..Default::default() };
    // SAFETY: The structure has the size that it says, and the handle is closed afterwards.
    let is_known = unsafe {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process).ok()?;
        let result = K32GetProcessMemoryInfo(handle, &mut counters, size);
        let _ = CloseHandle(handle);
        result.as_bool()
    };
    is_known.then_some(counters.PeakPagefileUsage as f64 / 1_048_576.0)
}

/// The process with this name that was started by this one.
#[cfg(windows)]
fn child(name: &str) -> Option<u32> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
    };

    let (own, mut found) = (std::process::id(), None);
    let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
    // SAFETY: The structure has the size that it says, and the list is closed afterwards.
    unsafe {
        let list = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0).ok()?;
        let mut is_one = Process32FirstW(list, &mut entry).is_ok();
        while is_one && found.is_none() {
            let length = entry.szExeFile.iter().position(|&unit| unit == 0).unwrap_or(entry.szExeFile.len());
            let program = String::from_utf16_lossy(&entry.szExeFile[..length]);
            if entry.th32ParentProcessID == own && program.eq_ignore_ascii_case(name) {
                found = Some(entry.th32ProcessID);
            }
            is_one = Process32NextW(list, &mut entry).is_ok();
        }
        let _ = CloseHandle(list);
    }
    found
}

/// The check only runs on Windows.
#[cfg(not(windows))]
pub fn most_of_child(_program: &Path) -> Option<f64> {
    None
}
