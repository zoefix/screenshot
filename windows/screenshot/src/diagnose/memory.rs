//! How much memory another process has.

use std::fmt;

use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::ProcessStatus::{
    K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX2,
};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};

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

pub fn of(process: u32) -> Option<Memory> {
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
