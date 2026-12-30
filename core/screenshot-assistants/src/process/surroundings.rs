use std::env;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// Everything that an assistant may know about this computer. Keys for paid interfaces are left out on purpose: with
/// one of them set, an assistant would bill it instead of using the plan of the user.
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

const SYSTEM: [&str; 6] = ["/opt/homebrew/bin", "/usr/local/bin", "/usr/bin", "/bin", "/usr/sbin", "/sbin"];

pub(crate) type Surroundings = Vec<(OsString, OsString)>;

pub(crate) fn basic() -> Surroundings {
    PASSED.iter().filter_map(|name| Some(((*name).into(), env::var_os(name)?))).collect()
}

/// With a `PATH` on which the program finds what it was installed with, such as `node`.
pub(crate) fn with_path(program: &Path) -> Surroundings {
    let mut all = basic();
    let folders = program.parent().map(PathBuf::from).into_iter().chain(SYSTEM.iter().map(PathBuf::from));
    all.push(("PATH".into(), env::join_paths(folders).unwrap_or_else(|_| "/usr/bin:/bin".into())));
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
