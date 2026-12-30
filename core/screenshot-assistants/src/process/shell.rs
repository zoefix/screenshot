//! An app that was not started from a terminal does not get the `PATH` that the user has set up for it, so a login shell
//! is asked: only when a program was not in any of the usual places.

use std::env;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, PoisonError, mpsc};
use std::thread;
use std::time::Duration;

const PATIENCE: Duration = Duration::from_secs(5);
const MARK: &str = "--screenshot-path--";

/// What the first folder in the user's own `PATH` has to offer. This process does not live for long, so the shell is
/// only asked once.
pub(super) fn search(offer: impl Fn(&Path) -> Option<PathBuf>) -> Option<PathBuf> {
    static KNOWN: Mutex<Option<Vec<PathBuf>>> = Mutex::new(None);
    let mut known = KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    let folders = known.get_or_insert_with(|| {
        let shell = env::var_os("SHELL").map_or_else(|| "/bin/zsh".into(), PathBuf::from);
        ask(&shell, PATIENCE).unwrap_or_default()
    });
    folders.iter().find_map(|folder| offer(folder))
}

fn ask(shell: &Path, patience: Duration) -> Option<Vec<PathBuf>> {
    let kind = shell.file_name()?.to_str()?;
    if !shell.is_absolute() || !["zsh", "bash", "fish"].contains(&kind) {
        return None;
    }
    let mut command = Command::new(shell);
    command.args(["-l", "-i"]);
    if kind != "fish" {
        // With job control the shell would try to take over the terminal that it does not own.
        command.arg("+m");
    }
    command.arg("-c").arg(format!("printf '%s\\n' '{MARK}'; /usr/bin/printenv PATH; printf '%s\\n' '{MARK}'"));
    command.env_clear().env("PATH", "/usr/bin:/bin:/usr/sbin:/sbin").env("SHELL", shell).env("TERM", "xterm-256color");
    let passed = ["HOME", "USER", "LOGNAME", "LANG", "TMPDIR"];
    command.envs(passed.into_iter().filter_map(|name| Some((name, env::var_os(name)?))));
    command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut child = command.spawn().ok()?;
    let mut output = child.stdout.take()?;
    let (send, get) = mpsc::channel();
    thread::spawn(move || {
        // Startup files may leave something running that keeps the output open for good.
        let (mut all, mut part) = (Vec::new(), [0; 4096]);
        while all.len() < 1 << 20 {
            match output.read(&mut part) {
                Ok(length) if length > 0 => all.extend_from_slice(&part[..length]),
                _ => return,
            }
            if let Some(path) = read(&String::from_utf8_lossy(&all)) {
                let _ = send.send(path);
                return;
            }
        }
    });
    let path = get.recv_timeout(patience).ok();
    let _ = child.kill();
    let _ = child.wait();
    path
}

fn read(output: &str) -> Option<Vec<PathBuf>> {
    let (_, rest) = output.split_once(&format!("{MARK}\n"))?;
    let (path, _) = rest.split_once(&format!("\n{MARK}"))?;
    // A relative entry would depend on where the app happens to run.
    Some(env::split_paths(path).filter(|folder| folder.is_absolute()).collect())
}

#[cfg(all(test, unix))]
mod tests {
    use std::time::Instant;

    use super::*;

    #[test]
    fn startup_noise_does_not_matter() {
        let output = format!("welcome!\n{MARK}\n/a/bin:relative::/b/bin\n{MARK}\nbye\n");
        assert_eq!(read(&output).unwrap(), [PathBuf::from("/a/bin"), "/b/bin".into()]);
        assert_eq!(read("welcome!\n"), None);
        assert_eq!(read(&format!("{MARK}\n/a/bin")), None);
    }

    #[test]
    fn only_shells_that_are_known() {
        assert_eq!(ask(Path::new("/bin/echo"), PATIENCE), None);
        assert_eq!(ask(Path::new("zsh"), PATIENCE), None);
    }

    #[test]
    fn does_not_wait_for_what_startup_files_leave_running() {
        let folder = env::temp_dir().join(format!("shell-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let shell = folder.join("zsh");
        let script = format!("#!/bin/sh\nsleep 3 &\nprintf '%s\\n' hello '{MARK}' /a/bin '{MARK}'\n");
        std::fs::write(&shell, script).unwrap();
        std::fs::set_permissions(&shell, std::os::unix::fs::PermissionsExt::from_mode(0o700)).unwrap();
        let began = Instant::now();
        let path = ask(&shell, PATIENCE);
        let _ = std::fs::remove_dir_all(&folder);
        assert_eq!(path, Some(vec!["/a/bin".into()]));
        assert!(began.elapsed() < Duration::from_secs(2), "{:?}", began.elapsed());
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn asks_a_real_shell() {
        let path = ask(Path::new("/bin/bash"), PATIENCE).unwrap();
        assert!(path.contains(&"/usr/bin".into()), "{path:?}");
    }
}
