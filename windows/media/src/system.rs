//! What a process needs before it can use Media Foundation, and a thread that must not be late.

use windows::Win32::Foundation::HANDLE;
use windows::Win32::Media::MediaFoundation::{MF_VERSION, MFSTARTUP_FULL, MFShutdown, MFStartup};
use windows::Win32::Media::{timeBeginPeriod, timeEndPeriod};
use windows::Win32::System::LibraryLoader::{LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW};
use windows::Win32::System::Threading::{
    AvRevertMmThreadCharacteristics, AvSetMmThreadCharacteristicsW, GetCurrentProcess,
    PROCESS_POWER_THROTTLING_CURRENT_VERSION, PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION,
    PROCESS_POWER_THROTTLING_STATE, ProcessPowerThrottling, SetProcessInformation,
};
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

/// Until this is dropped, this process can wait for a single millisecond. Usually each wait takes up to 15.6, and the
/// encoders of Intel wait twice for every picture: like that they only get through 30 of them in a second.
#[derive(Debug)]
pub struct ShortWaits(());

impl ShortWaits {
    pub fn begin() -> Self {
        // Windows 11 forgets the wish while nobody can see a window of the process, unless it hears this.
        let state = PROCESS_POWER_THROTTLING_STATE {
            Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
            ControlMask: PROCESS_POWER_THROTTLING_IGNORE_TIMER_RESOLUTION,
            StateMask: 0,
        };
        let length = size_of_val(&state) as u32;
        // SAFETY: The structure is only read, and has this length. Windows 10 does not know it, and never forgets.
        unsafe {
            let state = (&raw const state).cast();
            let _ = SetProcessInformation(GetCurrentProcess(), ProcessPowerThrottling, state, length);
            timeBeginPeriod(1);
        }
        Self(())
    }
}

impl Drop for ShortWaits {
    fn drop(&mut self) {
        // SAFETY: Belongs to the beginning above.
        unsafe { timeEndPeriod(1) };
    }
}
