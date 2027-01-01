//! Keeps the computer and its display awake.

use windows::Win32::System::Power::{ES_CONTINUOUS, ES_DISPLAY_REQUIRED, ES_SYSTEM_REQUIRED, SetThreadExecutionState};

/// As long as this is there, neither the display nor the computer falls asleep by itself. Stays on the thread that has
/// made it.
#[derive(Debug)]
pub struct Awake(std::marker::PhantomData<*const ()>);

impl Awake {
    pub fn stay() -> Self {
        // SAFETY: Only tells the system what this thread needs.
        unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_DISPLAY_REQUIRED | ES_SYSTEM_REQUIRED) };
        Self(std::marker::PhantomData)
    }
}

impl Drop for Awake {
    fn drop(&mut self) {
        // SAFETY: As above.
        unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
    }
}
