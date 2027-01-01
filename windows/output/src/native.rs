//! The little that every system does in its own way. The app runs on Windows only, but its tests run everywhere.

use std::io;
use std::path::Path;

use crate::files::Moment;

/// What a clock on the wall shows.
#[cfg(windows)]
pub fn now() -> Moment {
    // SAFETY: Only returns the time.
    let time = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    Moment { date: [time.wYear, time.wMonth, time.wDay], time: [time.wHour, time.wMinute, time.wSecond] }
}

/// Always the same moment, so that tests know what comes of it.
#[cfg(not(windows))]
pub fn now() -> Moment {
    Moment { date: [2026, 12, 29], time: [14, 20, 36] }
}

/// Gives a file another name in the same folder, but never one that is taken.
#[cfg(windows)]
pub fn rename_to_new(from: &Path, to: &Path) -> io::Result<()> {
    use windows::Win32::Storage::FileSystem::{MOVE_FILE_FLAGS, MoveFileExW};
    use windows::core::HSTRING;

    // In this form a path may be longer than 260 characters. Some drives cannot say it, and then the usual one has to
    // do.
    let folder = to.parent().and_then(|folder| std::fs::canonicalize(folder).ok());
    let long = |path: &Path| match (&folder, path.file_name()) {
        (Some(folder), Some(name)) => HSTRING::from(folder.join(name).as_path()),
        _ => HSTRING::from(path),
    };
    // SAFETY: Both names live until the call returns.
    unsafe { MoveFileExW(&long(from), &long(to), MOVE_FILE_FLAGS(0)) }.map_err(io::Error::from)
}

#[cfg(not(windows))]
pub fn rename_to_new(from: &Path, to: &Path) -> io::Result<()> {
    std::fs::hard_link(from, to)?;
    std::fs::remove_file(from)
}
