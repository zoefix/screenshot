//! What only Windows can do.

mod folder;
mod network;
mod programs;
mod setup_file;

use windows::Win32::System::LibraryLoader::{LOAD_LIBRARY_SEARCH_SYSTEM32, SetDefaultDllDirectories};

pub use folder::{Workspace, clear_workspaces, is_installed};
pub use network::WinHttp;
pub use programs::{launch, quit, wait_for};
pub use setup_file::{Download, SetupFile};

/// Libraries that are loaded later come from the system's folder, too, and not from wherever the program is.
pub fn limit_libraries() {
    // SAFETY: Only sets where to look.
    unsafe {
        let _ = SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32);
    }
}
