//! The programs of the app that are running. Others have the same names, so it is always the path that tells which are
//! meant.

use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::Path;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HANDLE, LPARAM, WAIT_OBJECT_0, WPARAM};
use windows::Win32::System::ProcessStatus::EnumProcesses;
use windows::Win32::System::Threading::{
    CREATE_BREAKAWAY_FROM_JOB, CreateMutexW, CreateProcessW, GetExitCodeProcess, INFINITE, OpenProcess,
    PROCESS_CREATION_FLAGS, PROCESS_INFORMATION, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, QueryFullProcessImageNameW, STARTUPINFOW, TerminateProcess,
    WaitForSingleObject,
};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GetWindowThreadProcessId, PostMessageW, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_CLOSE, WM_NULL,
};
use windows::core::{HSTRING, PCWSTR, PWSTR, w};

use crate::place::PROGRAM;

/// The window of the program that stays open, which ends that program when it is closed.
const CLASS: PCWSTR = w!("io.github.zoefix.screenshot");
const TITLE: PCWSTR = w!("Screenshot");
/// While somebody has this name, the program ends as soon as it is started.
const ONLY_ONE: PCWSTR = w!(r"Local\io.github.zoefix.screenshot");

/// Long enough to finish what somebody has begun.
const PATIENCE: Duration = Duration::from_secs(15);
/// For everything that only works for the program that stays open, and is of no use without it.
const LESS_PATIENCE: Duration = Duration::from_secs(5);

/// As long as this exists, nothing of the app runs, and whoever starts it sees it end at once.
#[derive(Debug)]
pub struct Quiet {
    pub was_open: bool,
    _name: Option<OwnedHandle>,
}

/// Something did not end. The program that stays open may be in the middle of its work, so nobody forces it.
#[derive(Debug)]
pub struct Busy {
    /// The program that stays open was closed, and has to be opened again.
    pub was_open: bool,
}

#[derive(Debug)]
struct Program {
    id: u32,
    /// In small letters.
    path: String,
    process: OwnedHandle,
}

/// Ends everything that runs from the folder of the app, apart from this program and the uninstaller.
pub fn quit(app: &Path) -> Result<Quiet, Busy> {
    let mut quiet = Quiet { was_open: false, _name: take_name() };
    let deadline = Instant::now() + PATIENCE;
    loop {
        let open: Vec<Program> = running_in(app).into_iter().filter(|program| program.is(PROGRAM)).collect();
        let Some(first) = open.first() else { break };
        if Instant::now() > deadline {
            return Err(Busy { was_open: false });
        }
        quiet.was_open = true;
        // Once is not enough: an open menu swallows it.
        ask_to_close(&open);
        first.has_ended_within(Duration::from_millis(500));
    }

    let deadline = Instant::now() + LESS_PATIENCE;
    loop {
        let others = running_in(app);
        let Some(first) = others.first() else { return Ok(quiet) };
        if Instant::now() > deadline + LESS_PATIENCE {
            return Err(Busy { was_open: quiet.was_open });
        }
        let is_late = Instant::now() > deadline;
        // Another updater is waiting for this very setup, and would never end by itself.
        others.iter().filter(|other| is_late || other.is("screenshot-updater.exe")).for_each(Program::end);
        first.has_ended_within(Duration::from_millis(100));
    }
}

fn take_name() -> Option<OwnedHandle> {
    // SAFETY: The handle belongs to nobody else.
    unsafe { CreateMutexW(None, false, ONLY_ONE).ok().map(|name| OwnedHandle::from_raw_handle(name.0)) }
}

/// The way Windows asks as well when somebody signs out. Whoever does not listen now would only hear it later, when
/// nobody wants it any more, and is not asked at all.
fn ask_to_close(programs: &[Program]) {
    let mut last = None;
    // SAFETY: Only looks at windows, and sends messages without pointers.
    unsafe {
        while let Ok(window) = FindWindowExW(None, last, CLASS, TITLE) {
            let (mut id, nothing) = (0, (WPARAM(0), LPARAM(0)));
            GetWindowThreadProcessId(window, Some(&mut id));
            if programs.iter().any(|program| program.id == id)
                && SendMessageTimeoutW(window, WM_NULL, nothing.0, nothing.1, SMTO_ABORTIFHUNG, 500, None).0 != 0
            {
                let _ = PostMessageW(Some(window), WM_CLOSE, nothing.0, nothing.1);
            }
            last = Some(window);
        }
    }
}

fn running_in(app: &Path) -> Vec<Program> {
    // The name that somebody uses for the folder, and the one that Windows has for it.
    let folders = [app.to_owned(), app.canonicalize().unwrap_or_else(|_| app.to_owned())];
    let folders = folders.map(|folder| format!("{}\\", simple(&folder).trim_end_matches('\\')));
    processes()
        .into_iter()
        .filter(|&id| id != std::process::id())
        .filter_map(Program::open)
        .filter(|program| folders.iter().any(|folder| program.path.starts_with(folder)))
        .filter(|program| !program.name().starts_with("unins"))
        // One that has ended can still be there for a while, for whoever wants to know how.
        .filter(|program| !program.has_ended_within(Duration::ZERO))
        .collect()
}

fn simple(path: &Path) -> String {
    path.to_string_lossy().trim_start_matches(r"\\?\").to_lowercase()
}

fn processes() -> Vec<u32> {
    let mut ids = vec![0_u32; 1024];
    loop {
        let (size, mut used) = (size_of_val(ids.as_slice()) as u32, 0);
        // SAFETY: The size is that of the list.
        if unsafe { EnumProcesses(ids.as_mut_ptr(), size, &mut used) }.is_err() {
            return Vec::new();
        }
        // A full list may not be the whole one.
        if used < size {
            ids.truncate(used as usize / size_of::<u32>());
            return ids;
        }
        ids.resize(ids.len() * 2, 0);
    }
}

impl Program {
    /// None for a process that this user may not even look at.
    fn open(id: u32) -> Option<Self> {
        let little = PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE;
        let mut path = vec![0_u16; 1 << 15];
        let mut length = path.len() as u32;
        // SAFETY: The handle belongs to nobody else, and the length is that of the buffer.
        let process = unsafe {
            let process =
                OpenProcess(little | PROCESS_TERMINATE, false, id).or_else(|_| OpenProcess(little, false, id));
            let process = OwnedHandle::from_raw_handle(process.ok()?.0);
            let place = PWSTR(path.as_mut_ptr());
            QueryFullProcessImageNameW(HANDLE(process.as_raw_handle()), PROCESS_NAME_WIN32, place, &mut length).ok()?;
            process
        };
        let path = String::from_utf16_lossy(path.get(..length as usize)?);
        // Only a short name like RUNNER~1 does not say what it stands for.
        let long = path.contains('~').then(|| Path::new(&path).canonicalize().ok()).flatten();
        Some(Self { id, path: simple(long.as_deref().unwrap_or(Path::new(&path))), process })
    }

    fn name(&self) -> &str {
        self.path.rsplit('\\').next().unwrap_or_default()
    }

    fn is(&self, name: &str) -> bool {
        self.name().eq_ignore_ascii_case(name)
    }

    fn has_ended_within(&self, time: Duration) -> bool {
        // SAFETY: The handle is open.
        unsafe { WaitForSingleObject(HANDLE(self.process.as_raw_handle()), time.as_millis() as u32) == WAIT_OBJECT_0 }
    }

    fn end(&self) {
        // SAFETY: The handle is open. Without the right to do so, nothing happens.
        unsafe {
            let _ = TerminateProcess(HANDLE(self.process.as_raw_handle()), 0);
        }
    }
}

/// Starts a program by its full path. It inherits nothing, so that nobody waits for it at the end of a pipe.
pub fn launch(program: &Path, arguments: &str) -> io::Result<OwnedHandle> {
    let start = |flags: PROCESS_CREATION_FLAGS| -> io::Result<OwnedHandle> {
        let (path, folder) = (HSTRING::from(program), program.parent().map(HSTRING::from).unwrap_or_default());
        let line = format!("\"{}\" {arguments}", program.display());
        let mut line: Vec<u16> = line.encode_utf16().chain([0]).collect();
        let wishes = STARTUPINFOW { cb: size_of::<STARTUPINFOW>() as u32, ..Default::default() };
        let mut process = PROCESS_INFORMATION::default();
        // SAFETY: All texts end with a zero and live during the call. Both handles belong to nobody else.
        unsafe {
            let line = Some(PWSTR(line.as_mut_ptr()));
            CreateProcessW(&path, line, None, None, false, flags, None, &folder, &wishes, &mut process)?;
            drop(OwnedHandle::from_raw_handle(process.hThread.0));
            Ok(OwnedHandle::from_raw_handle(process.hProcess.0))
        }
    };
    // Whoever has started this program may have made sure that everything ends together with it, which is what the
    // setup must not do. Not everybody permits this.
    start(CREATE_BREAKAWAY_FROM_JOB).or_else(|_| start(PROCESS_CREATION_FLAGS(0)))
}

/// Waits for the end of a process. Returns what it ended with.
pub fn wait_for(process: &OwnedHandle) -> io::Result<u32> {
    let (process, mut code) = (HANDLE(process.as_raw_handle()), 0);
    // SAFETY: The handle is open.
    unsafe {
        WaitForSingleObject(process, INFINITE);
        GetExitCodeProcess(process, &mut code)?;
    }
    Ok(code)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    const ENDLESS: &str = "--ignored --exact system::programs::tests::goes_on_for_a_minute";

    /// Other tests start this as a process of its own, which does not end by itself.
    #[test]
    #[ignore = "only stands for a program"]
    fn goes_on_for_a_minute() {
        std::thread::sleep(Duration::from_secs(60));
    }

    #[test]
    fn waits_for_what_it_starts() {
        let system = Path::new(&std::env::var_os("SystemRoot").unwrap()).join("System32");
        assert_eq!(wait_for(&launch(&system.join("cmd.exe"), "/d /c exit 7").unwrap()).unwrap(), 7);
        assert!(launch(&system.join("there is no such program.exe"), "").is_err());
    }

    #[test]
    fn ends_only_what_runs_from_the_folder() {
        let folder = std::env::temp_dir().join(format!("screenshot-programs-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        let (original, copy) = (std::env::current_exe().unwrap(), folder.join("screenshot-updater.exe"));
        fs::copy(&original, &copy).unwrap();

        let (ours, other) = (launch(&copy, ENDLESS).unwrap(), launch(&original, ENDLESS).unwrap());
        assert_eq!(running_in(&folder).len(), 1);
        let quiet = quit(&folder).unwrap();
        assert!(!quiet.was_open, "it is not the program that stays open");
        assert!(running_in(&folder).is_empty());
        assert_eq!(wait_for(&ours).unwrap(), 0);

        let other = Program { id: 0, path: String::new(), process: other };
        assert!(!other.has_ended_within(Duration::ZERO));
        other.end();
        let _ = fs::remove_dir_all(&folder);
    }
}
