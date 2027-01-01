use std::env;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// Everything that an assistant may know about this computer. Keys for paid interfaces are left out on purpose: with
/// one of them set, an assistant would bill it instead of using the plan of the user.
#[cfg(not(windows))]
const PASSED: [&str; 17] = [
    "HOME",
    "USER",
    "LOGNAME",
    "SHELL",
    "LANG",
    "LC_ALL",
    "LC_CTYPE",
    "TMPDIR",
    "HTTP_PROXY",
    "HTTPS_PROXY",
    "ALL_PROXY",
    "NO_PROXY",
    "http_proxy",
    "https_proxy",
    "all_proxy",
    "no_proxy",
    "CODEX_HOME",
];

/// Without the first ones hardly any program starts on Windows.
#[cfg(windows)]
const PASSED: [&str; 29] = [
    "SystemRoot",
    "SystemDrive",
    "windir",
    "ComSpec",
    "PATHEXT",
    "OS",
    "NUMBER_OF_PROCESSORS",
    "PROCESSOR_ARCHITECTURE",
    "ProgramData",
    "ProgramFiles",
    "ProgramFiles(x86)",
    "ProgramW6432",
    "CommonProgramFiles",
    "USERPROFILE",
    "HOMEDRIVE",
    "HOMEPATH",
    "USERNAME",
    "APPDATA",
    "LOCALAPPDATA",
    "TEMP",
    "TMP",
    "LANG",
    "HTTP_PROXY",
    "HTTPS_PROXY",
    "ALL_PROXY",
    "NO_PROXY",
    "CODEX_HOME",
    "QWEN_HOME",
    "DSH_HOME",
];

#[cfg(not(windows))]
fn system() -> Vec<PathBuf> {
    let all = ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin", "/usr/sbin", "/sbin"];
    all.map(PathBuf::from).into()
}

#[cfg(windows)]
fn system() -> Vec<PathBuf> {
    let root = env::var_os("SystemRoot").map(PathBuf::from);
    root.map(|root| vec![root.join("System32"), root]).unwrap_or_default()
}

pub(crate) type Surroundings = Vec<(OsString, OsString)>;

pub(crate) fn basic() -> Surroundings {
    PASSED.iter().filter_map(|name| Some(((*name).into(), env::var_os(name)?))).collect()
}

/// With a `PATH` on which the program finds what it was installed with, such as `node`.
pub(crate) fn with_path(program: &Path) -> Surroundings {
    let mut all = basic();
    #[cfg(windows)]
    let node = super::find::runner(program).and_then(|(node, _)| node.parent().map(PathBuf::from));
    #[cfg(not(windows))]
    let node = None;
    let folders = program.parent().map(PathBuf::from).into_iter().chain(node).chain(system());
    all.push(("PATH".into(), env::join_paths(folders).unwrap_or_default()));
    all
}

/// Where somebody who is shut in puts things aside. Elsewhere the system has a place for that which they may use.
pub(crate) fn with_room(mut all: Surroundings, ours: &Path) -> Surroundings {
    if cfg!(windows) {
        let aside = ours.join("aside");
        // Without it they say themselves what they are missing.
        let _ = super::private(&aside);
        all.extend(["TEMP", "TMP"].map(|name| (name.into(), aside.clone().into())));
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_else_gets_through() {
        for (name, _) in with_path(Path::new("/x/bin/codex")) {
            let name = name.into_string().unwrap();
            assert!(name == "PATH" || PASSED.contains(&&*name), "{name}");
        }
    }
}
