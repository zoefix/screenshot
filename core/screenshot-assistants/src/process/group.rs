//! A program and everybody that it has started. It begins a group of its own, which has the number of its first process
//! for as long as anybody is in it, even when that one has left.

use std::process::Child;

/// How a process has ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Exit {
    Code(i32),
    Signal,
}

/// Whether and how a process has ended. This does not take leave of it, so nobody else can get its number before `end`.
#[cfg(unix)]
pub(super) fn exit(process: &mut Child) -> Option<Exit> {
    // SAFETY: It consists of numbers and a pointer, for which zeros are fine.
    let mut about: libc::siginfo_t = unsafe { std::mem::zeroed() };
    let how = libc::WEXITED | libc::WNOHANG | libc::WNOWAIT;
    // SAFETY: `about` outlives the call, and nothing else is written to.
    if unsafe { libc::waitid(libc::P_PID, process.id(), &raw mut about, how) } != 0 {
        // A signal has come in between, or there is no such process any more.
        let is_gone = std::io::Error::last_os_error().raw_os_error() == Some(libc::ECHILD);
        return is_gone.then_some(Exit::Signal);
    }
    // SAFETY: It is either still full of zeros or tells about a process that has ended, and that has both of these.
    let (number, status) = unsafe { (about.si_pid(), about.si_status()) };
    let is_code = about.si_code == libc::CLD_EXITED;
    (number != 0).then_some(if is_code { Exit::Code(status) } else { Exit::Signal })
}

#[cfg(not(unix))]
pub(super) fn exit(process: &mut Child) -> Option<Exit> {
    let status = process.try_wait().ok()??;
    Some(status.code().map_or(Exit::Signal, Exit::Code))
}

/// Ends all of a group, whether its first process is still there or has left the others behind.
pub(super) fn end(process: &mut Child) {
    #[cfg(unix)]
    if let Ok(group) = libc::pid_t::try_from(process.id()) {
        // SAFETY: Takes nothing but numbers. Nobody has taken leave of the process yet, so this one is still its own.
        unsafe { libc::killpg(group, libc::SIGKILL) };
    }
    let _ = process.kill();
    let _ = process.wait();
}

/// Has a program begin its group away from any terminal. A shell in a terminal that listens to another group would wait
/// for its turn for good.
#[cfg(unix)]
pub(super) fn apart(command: &mut std::process::Command) {
    let leave = || {
        // SAFETY: Takes nothing, and is one of the few calls that are allowed at this point.
        if unsafe { libc::setsid() } < 0 { Err(std::io::Error::last_os_error()) } else { Ok(()) }
    };
    // SAFETY: Between the two halves of a start nothing may be allocated or locked, and `leave` does neither.
    unsafe { std::os::unix::process::CommandExt::pre_exec(command, leave) };
}

#[cfg(not(unix))]
pub(super) fn apart(_command: &mut std::process::Command) {}

#[cfg(all(test, unix))]
pub(super) fn is_there(process: &str) -> bool {
    let mut look = std::process::Command::new("/bin/ps");
    look.args(["-p", process]).output().unwrap().status.success()
}

/// Whether a process goes within a moment.
#[cfg(all(test, unix))]
pub(super) fn goes(process: &str) -> bool {
    use std::time::{Duration, Instant};

    let until = Instant::now() + Duration::from_secs(2);
    while is_there(process) {
        if Instant::now() > until {
            return false;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    true
}
