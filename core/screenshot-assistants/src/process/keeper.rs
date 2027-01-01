//! What Windows has for holding the processes of an assistant together and for shutting them in. This program starts itself once more in
//! front of every assistant, gives up what the assistant may not have, and then starts it: whoever is started gets no more than that.

use std::ffi::{OsStr, OsString};
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, io, process};

use windows::Win32::Foundation::{CloseHandle, HANDLE, HLOCAL, LocalFree, WAIT_TIMEOUT};
use windows::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1, SE_FILE_OBJECT, SetNamedSecurityInfoW,
};
use windows::Win32::Security::{
    ACL, CreateWellKnownSid, GetLengthSid, GetSecurityDescriptorSacl, LABEL_SECURITY_INFORMATION, PSECURITY_DESCRIPTOR,
    PSID, SID_AND_ATTRIBUTES, SetTokenInformation, TOKEN_ADJUST_DEFAULT, TOKEN_MANDATORY_LABEL, TokenIntegrityLevel,
    WinLowLabelSid,
};
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
    SetInformationJobObject,
};
use windows::Win32::System::SystemServices::SE_GROUP_INTEGRITY;
use windows::Win32::System::Threading::{
    CREATE_NO_WINDOW, GetCurrentProcess, OpenProcess, OpenProcessToken, PROCESS_SYNCHRONIZE, WaitForSingleObject,
};
use windows::core::{BOOL, HSTRING, PCWSTR, w};

/// What makes this program stand in front of an assistant. Nobody else is meant to use it.
const ARGUMENT: &str = "--keep";
const OPEN: &str = "open";
const CAGED: &str = "caged";
/// What is started is a whole app, which would show its windows unless it is told to run a script.
const APP: &str = "app";
const PROGRAM: &str = "program";
const NAME: &str = "screenshot-assistants.exe";
/// Without a console that people would see.
pub(super) const UNSEEN: u32 = CREATE_NO_WINDOW.0;
/// No identifier is longer than 68 bytes.
const LONGEST: usize = 17;
/// Programs in JavaScript, which need another one to run them.
const SCRIPTS: [&str; 3] = ["js", "mjs", "cjs"];

/// Keeps an assistant if this process was started for that, and returns when it has ended, with its code.
pub fn keep() -> Option<i32> {
    let mut args = env::args_os().skip(1);
    if args.next().as_deref() != Some(OsStr::new(ARGUMENT)) {
        return None;
    }
    let is_caged = match args.next().as_deref().and_then(OsStr::to_str) {
        Some(CAGED) => true,
        Some(OPEN) => false,
        _ => return Some(64),
    };
    let is_app = args.next().as_deref() == Some(OsStr::new(APP));
    let Some(program) = args.next() else { return Some(64) };
    // Without that nobody is started.
    if together().and_then(|()| if is_caged { lower() } else { Ok(()) }).is_err() {
        return Some(1);
    }
    let mut command = Command::new(program);
    command.args(args).creation_flags(UNSEEN);
    if is_app {
        command.env("ELECTRON_RUN_AS_NODE", "1");
    }
    let code = command.status().map(|status| status.code().unwrap_or(1));
    Some(code.unwrap_or(127))
}

/// What to start so that `program` and everybody that it starts end together. In a cage it can change nothing but what is in folders
/// that `open_to_all` was called for. It can still read.
pub(super) fn kept(program: &Path, args: &[&OsStr], is_caged: bool) -> io::Result<(PathBuf, Vec<OsString>)> {
    let me = own_program()?;
    if program == me {
        return Ok((me, args.iter().map(OsString::from).collect()));
    }
    let mut all: Vec<OsString> = vec![ARGUMENT.into(), if is_caged { CAGED } else { OPEN }.into()];
    let kind = program.extension().and_then(OsStr::to_str).unwrap_or_default();
    let is_script = SCRIPTS.iter().any(|script| kind.eq_ignore_ascii_case(script));
    let (runner, is_app) = if is_script {
        let (runner, is_app) = super::find::runner(program).ok_or(io::ErrorKind::NotFound)?;
        (Some(runner), is_app)
    } else {
        (None, false)
    };
    all.push(if is_app { APP } else { PROGRAM }.into());
    all.extend(runner.map(OsString::from));
    all.extend(is_app.then(|| "--expose-internals".into()));
    all.push(program.into());
    all.extend(args.iter().map(OsString::from));
    Ok((me, all))
}

/// Next to this one, or next to the folder of a test.
fn own_program() -> io::Result<PathBuf> {
    let here = env::current_exe()?;
    let folders = [here.parent(), here.parent().and_then(Path::parent)];
    let mut places = folders.into_iter().flatten().map(|folder| folder.join(NAME));
    places.find(|file| file.is_file()).ok_or_else(|| io::ErrorKind::NotFound.into())
}

fn owned(handle: HANDLE) -> OwnedHandle {
    // SAFETY: Only called for handles that were opened just now, and that nobody else has.
    unsafe { OwnedHandle::from_raw_handle(handle.0) }
}

/// Everybody that this process starts from now on ends with it, however that comes.
pub(super) fn together() -> io::Result<()> {
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.LimitFlags =
        JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE | JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION;
    // SAFETY: The structure is the one for this class.
    unsafe {
        let job = CreateJobObjectW(None, PCWSTR::null())?;
        let size = size_of_val(&limits) as u32;
        SetInformationJobObject(job, JobObjectExtendedLimitInformation, (&raw const limits).cast(), size)?;
        AssignProcessToJobObject(job, GetCurrentProcess())?;
        // The last handle ends everybody in the job. This one closes when the process ends, and not before.
        std::mem::forget(owned(job));
    }
    Ok(())
}

/// From now on Windows counts this process, and whomever it starts, among those with few rights, which cannot write to anything of
/// the others, whatever the permissions say. There is no way back.
fn lower() -> io::Result<()> {
    let mut place = [0_u32; LONGEST];
    let mut length = size_of_val(&place) as u32;
    // SAFETY: There is enough room for the identifier, and it stays where it is until the end.
    unsafe {
        let low = PSID(place.as_mut_ptr().cast());
        CreateWellKnownSid(WinLowLabelSid, None, Some(low), &mut length)?;
        let label =
            TOKEN_MANDATORY_LABEL { Label: SID_AND_ATTRIBUTES { Sid: low, Attributes: SE_GROUP_INTEGRITY as u32 } };
        let size = size_of_val(&label) as u32 + GetLengthSid(low);
        let mut token = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_DEFAULT, &mut token)?;
        let token = owned(token);
        SetTokenInformation(HANDLE(token.as_raw_handle()), TokenIntegrityLevel, (&raw const label).cast(), size)?;
    }
    Ok(())
}

/// Whether those in a cage may change what is in a folder of ours. Everything in it follows, unless it was told something else.
pub(super) fn open_to_all(folder: &Path, yes: bool) -> io::Result<()> {
    // A label that others with as few rights may write, or only those with the usual ones.
    let label = if yes { w!("S:(ML;OICI;NW;;;LW)") } else { w!("S:(ML;OICI;NW;;;ME)") };
    let mut descriptor = PSECURITY_DESCRIPTOR::default();
    // SAFETY: The system makes the descriptor, the list is a part of it, and both are freed once they were used.
    unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(label, SDDL_REVISION_1, &mut descriptor, None)?;
        let (mut is_there, mut is_usual, mut list) = (BOOL::default(), BOOL::default(), std::ptr::null_mut::<ACL>());
        let result = GetSecurityDescriptorSacl(descriptor, &mut is_there, &mut list, &mut is_usual).and_then(|()| {
            let name = HSTRING::from(folder.as_os_str());
            SetNamedSecurityInfoW(&name, SE_FILE_OBJECT, LABEL_SECURITY_INFORMATION, None, None, None, Some(list)).ok()
        });
        let _ = LocalFree(Some(HLOCAL(descriptor.0)));
        Ok(result?)
    }
}

/// Whether there is a process with this number.
pub(super) fn is_running(process: u32) -> bool {
    if process == process::id() {
        return true;
    }
    // SAFETY: Only waits for no time at all.
    unsafe {
        let Ok(handle) = OpenProcess(PROCESS_SYNCHRONIZE, false, process) else { return false };
        let is_running = WaitForSingleObject(handle, 0) == WAIT_TIMEOUT;
        let _ = CloseHandle(handle);
        is_running
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::process::Stdio;

    use super::*;
    use crate::process::remove;

    fn kept_shell(script: &str, is_caged: bool) -> Command {
        let shell = PathBuf::from(env::var_os("ComSpec").unwrap());
        let (program, args) = kept(&shell, &[OsStr::new("/d"), OsStr::new("/c")], is_caged).unwrap();
        let mut command = Command::new(program);
        command.args(args).raw_arg(script).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        command
    }

    #[test]
    fn what_belongs_to_the_user_stays_as_it_is() {
        let folder = env::temp_dir().join(format!("keeper-{}", process::id()));
        let (ours, closed, theirs) = (folder.join("ours"), folder.join("ours").join("closed"), folder.join("theirs"));
        for place in [&closed, &ours.join("inside"), &theirs] {
            fs::create_dir_all(place).unwrap();
        }
        fs::write(theirs.join("notes"), "theirs").unwrap();
        open_to_all(&closed, false).unwrap();
        open_to_all(&ours, true).unwrap();
        let does = |script: &str| kept_shell(script, true).current_dir(&folder).status().unwrap().success();
        for script in [
            "echo x> theirs\\notes",
            "del /q theirs\\notes & if exist theirs\\notes exit 1",
            "mkdir theirs\\new",
            "echo x> beside",
            "echo x> ours\\closed\\new",
        ] {
            assert!(!does(script), "{script}");
        }
        for script in ["type theirs\\notes", "echo x> ours\\mine", "echo x> ours\\inside\\mine", "echo x> nul"] {
            assert!(does(script), "{script}");
        }
        assert_eq!(fs::read_to_string(theirs.join("notes")).unwrap(), "theirs");
        remove(&folder);
        assert!(!folder.exists());
    }

    #[test]
    fn the_code_of_a_program_comes_back() {
        for (code, is_caged) in [(0, false), (3, false), (259, true)] {
            assert_eq!(kept_shell(&format!("exit {code}"), is_caged).status().unwrap().code(), Some(code));
        }
    }

    #[test]
    fn nobody_is_left_when_the_keeper_goes() {
        let mark = env::temp_dir().join(format!("keeper-left-{}", process::id()));
        // A program that starts another one and waits for it.
        let script = format!(
            "start /b cmd /d /c \"ping -n 4 127.0.0.1 >nul & echo x> \"{}\"\" & ping -n 30 127.0.0.1 >nul",
            mark.display()
        );
        let mut child = kept_shell(&script, false).spawn().unwrap();
        std::thread::sleep(std::time::Duration::from_millis(900));
        child.kill().unwrap();
        child.wait().unwrap();
        std::thread::sleep(std::time::Duration::from_secs(5));
        assert!(!mark.exists(), "the other one has gone on");
    }

    #[test]
    fn knows_who_is_there() {
        assert!(is_running(process::id()) && !is_running(4_294_967_292));
    }
}
