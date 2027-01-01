//! How much memory another process has, how much it works, and which ones it has started.

use std::fmt;
use std::time::Duration;

use windows::Win32::Foundation::{CloseHandle, FILETIME, HANDLE};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::ProcessStatus::{
    K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX2,
};
use windows::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_TERMINATE, TerminateProcess,
};

/// In megabytes.
#[derive(Debug, Clone, Copy)]
pub struct Memory {
    /// What the Task Manager shows. Windows before 11 does not tell, and then this is `committed`.
    pub private: f64,
    /// Everything the process has asked for, wherever it is.
    pub committed: f64,
}

impl fmt::Display for Memory {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{:.1} MB, {:.1} MB committed", self.private, self.committed)
    }
}

pub fn memory(process: u32) -> Option<Memory> {
    let mut counters = PROCESS_MEMORY_COUNTERS_EX2::default();
    let size = size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32;
    counters.cb = size;
    // SAFETY: The structure has the size that is given, and the handle is closed afterwards.
    let is_known = unsafe {
        let handle: HANDLE = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process).ok()?;
        let result = K32GetProcessMemoryInfo(handle, (&raw mut counters).cast::<PROCESS_MEMORY_COUNTERS>(), size);
        let _ = CloseHandle(handle);
        result.as_bool()
    };
    let megabytes = |bytes: usize| bytes as f64 / 1_048_576.0;
    let committed = megabytes(counters.PrivateUsage);
    let private = megabytes(counters.PrivateWorkingSetSize);
    is_known.then_some(Memory { private: if private > 0.0 { private } else { committed }, committed })
}

/// How long all of its threads together have worked since it has started.
pub fn work(process: u32) -> Option<Duration> {
    let mut times = [FILETIME::default(); 4];
    let [created, ended, kernel, user] = &mut times;
    // SAFETY: All places are valid during the call, and the handle is closed afterwards.
    unsafe {
        let handle: HANDLE = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, process).ok()?;
        let result = GetProcessTimes(handle, created, ended, kernel, user);
        let _ = CloseHandle(handle);
        result.ok()?;
    }
    // In steps of 100 nanoseconds.
    let steps = |time: FILETIME| u64::from(time.dwHighDateTime) << 32 | u64::from(time.dwLowDateTime);
    Some(Duration::from_nanos((steps(times[2]) + steps(times[3])) * 100))
}

/// The processes with this name that another one has started.
pub fn children(parent: u32, name: &str) -> Vec<u32> {
    let mut found = Vec::new();
    let mut entry = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
    // SAFETY: The structure has the size that it says, and the list is closed afterwards.
    unsafe {
        let Ok(list) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return found };
        let mut is_one = Process32FirstW(list, &mut entry).is_ok();
        while is_one {
            let length = entry.szExeFile.iter().position(|&unit| unit == 0).unwrap_or(entry.szExeFile.len());
            let own = String::from_utf16_lossy(&entry.szExeFile[..length]);
            if entry.th32ParentProcessID == parent && own.eq_ignore_ascii_case(name) {
                found.push(entry.th32ProcessID);
            }
            is_one = Process32NextW(list, &mut entry).is_ok();
        }
        let _ = CloseHandle(list);
    }
    found
}

/// Ends a process without asking it.
pub fn end(process: u32) -> Result<(), String> {
    // SAFETY: The handle is closed afterwards.
    unsafe {
        let handle = OpenProcess(PROCESS_TERMINATE, false, process).map_err(|error| error.to_string())?;
        let result = TerminateProcess(handle, 1);
        let _ = CloseHandle(handle);
        result.map_err(|error| error.to_string())
    }
}
