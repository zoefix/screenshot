//! What a process needs before it can use Media Foundation, and a thread that must not be late.

use windows::Win32::Foundation::HANDLE;
use windows::Win32::Media::MediaFoundation::{MF_VERSION, MFSTARTUP_FULL, MFShutdown, MFStartup};
use windows::Win32::System::LibraryLoader::{LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
use windows::Win32::System::Threading::{AvRevertMmThreadCharacteristics, AvSetMmThreadCharacteristicsW};
use windows::core::{PCWSTR, init_mta, w};

use crate::failure::{At, Failure, Outcome};

const LIBRARIES: [PCWSTR; 3] = [w!("mfplat.dll"), w!("mf.dll"), w!("mfreadwrite.dll")];

/// Whether this edition of Windows has Media Foundation at all. Those with an N in their name come without it, and
/// nobody may call it there.
pub fn is_available() -> bool {
    LIBRARIES.iter().all(|library| {
        // SAFETY: Comes from the folder of the system, and stays for as long as the process.
        unsafe { LoadLibraryExW(*library, None, LOAD_LIBRARY_SEARCH_SYSTEM32) }.is_ok()
    })
}

/// COM for all threads, and Media Foundation until this is dropped.
#[derive(Debug)]
pub struct System(());

impl System {
    pub fn start() -> Outcome<Self> {
        let step = "start Media Foundation";
        if !is_available() {
            return Err(Failure::new(step, "this edition of Windows comes without it"));
        }
        init_mta().at("start COM")?;
        // SAFETY: Ended when this object goes.
        unsafe { MFStartup(MF_VERSION, MFSTARTUP_FULL) }.at(step)?;
        Ok(Self(()))
    }
}

impl Drop for System {
    fn drop(&mut self) {
        // SAFETY: Belongs to the start above.
        let _ = unsafe { MFShutdown() };
    }
}

/// Until this is dropped, this thread comes before those of all usual programs, because pictures and sounds do not
/// wait. Only where there is Media Foundation.
#[derive(Debug)]
pub struct Urgent(Option<HANDLE>);

impl Urgent {
    pub fn begin() -> Self {
        let mut index = 0;
        // SAFETY: The name is one that every Windows knows. Without success everything works as well, only later at
        // times.
        Self(unsafe { AvSetMmThreadCharacteristicsW(w!("Capture"), &mut index) }.ok())
    }
}

impl Drop for Urgent {
    fn drop(&mut self) {
        if let Some(task) = self.0 {
            // SAFETY: Belongs to the call above, which was on the same thread: handles cannot be sent to another one.
            let _ = unsafe { AvRevertMmThreadCharacteristics(task) };
        }
    }
}
