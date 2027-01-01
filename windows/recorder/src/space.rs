//! A full disk harms everything else on the computer, too, so nothing is written any more before it comes to that.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread::{self, JoinHandle};
use std::time::Duration;

/// What has to stay free, in bytes.
#[cfg(windows)]
const RESERVE: u64 = 500 << 20;
/// How often to look.
const PAUSE: Duration = Duration::from_secs(1);

/// Whether the disk with this folder is almost full.
#[cfg(windows)]
pub fn is_short(folder: &Path) -> bool {
    use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    use windows::core::HSTRING;

    let mut free = 0;
    // SAFETY: Only fills in the number.
    let result = unsafe { GetDiskFreeSpaceExW(&HSTRING::from(folder), Some(&mut free), None, None) };
    result.is_ok() && free <= RESERVE
}

#[cfg(not(windows))]
pub fn is_short(_folder: &Path) -> bool {
    false
}

/// Keeps an eye on a disk, on a thread of its own: a disk that sleeps must not hold up anything.
#[derive(Debug)]
pub struct Watch {
    state: Arc<State>,
    thread: JoinHandle<()>,
}

#[derive(Debug, Default)]
struct State {
    is_short: AtomicBool,
    is_over: AtomicBool,
}

impl Watch {
    pub fn start(folder: PathBuf) -> Self {
        let state = Arc::new(State::default());
        let thread = {
            let state = state.clone();
            thread::spawn(move || {
                while !state.is_over.load(Ordering::Relaxed) {
                    state.is_short.store(is_short(&folder), Ordering::Relaxed);
                    thread::park_timeout(PAUSE);
                }
            })
        };
        Self { state, thread }
    }

    pub fn is_short(&self) -> bool {
        self.state.is_short.load(Ordering::Relaxed)
    }
}

impl Drop for Watch {
    fn drop(&mut self) {
        self.state.is_over.store(true, Ordering::Relaxed);
        self.thread.thread().unpark();
    }
}
