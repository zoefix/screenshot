use std::path::PathBuf;

#[cfg(windows)]
pub(super) use here::runner;

use crate::Assistant;

/// Where the program of an assistant is, or `None` when it is not installed.
pub(crate) fn find(assistant: Assistant) -> Option<PathBuf> {
    here::find(assistant)
}

#[cfg(not(windows))]
#[path = "find/unix.rs"]
mod here;
#[cfg(windows)]
#[path = "find/windows.rs"]
mod here;
