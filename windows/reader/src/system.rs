//! What this process may take from the computer.

use screenshot_reading::Urgency;

/// Comes before everything else. From here on libraries are loaded from the folder of the system only, and if that
/// cannot be made sure, nothing is done at all.
#[cfg(windows)]
pub fn is_prepared() -> bool {
    use windows::Win32::System::LibraryLoader::{LOAD_LIBRARY_SEARCH_SYSTEM32, SetDefaultDllDirectories};

    // SAFETY: Only sets where to look.
    unsafe { SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32) }.is_ok()
}

#[cfg(not(windows))]
pub fn is_prepared() -> bool {
    true
}

/// Reading takes all processors. Whoever waits for it gets their share like every other program, and what nobody waits for gets only
/// what all others leave.
#[cfg(windows)]
pub fn give_way(urgency: Urgency) {
    use windows::Win32::System::Threading::{
        GetCurrentProcess, IDLE_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS, SetPriorityClass,
    };

    let class = match urgency {
        // Below that it would take minutes on a computer that is busy with something else.
        Urgency::Wish => NORMAL_PRIORITY_CLASS,
        Urgency::Background => IDLE_PRIORITY_CLASS,
    };
    // SAFETY: The handle stands for this process and needs no closing. It works as well at its usual priority.
    let _ = unsafe { SetPriorityClass(GetCurrentProcess(), class) };
}

#[cfg(not(windows))]
pub fn give_way(urgency: Urgency) {
    let _ = urgency;
}
