//! Apps with the program inside them, the usual folders, and whatever the user's own shell knows.

use std::path::{Path, PathBuf};
use std::{env, fs};

#[cfg(unix)]
use super::super::shell::search;
use crate::Assistant;

/// There is no shell to ask.
#[cfg(not(unix))]
fn search(_offer: impl Fn(&Path) -> Option<PathBuf>) -> Option<PathBuf> {
    None
}

pub(super) fn find(assistant: Assistant) -> Option<PathBuf> {
    let usable = |file: &PathBuf| runs(file);
    let name = assistant.command();
    let own = apps(assistant).iter().map(PathBuf::from).find(usable);
    own.or_else(|| usual().into_iter().map(|folder| folder.join(name)).find(usable))
        .or_else(|| search(|folder| Some(folder.join(name)).filter(usable)))
}

fn apps(assistant: Assistant) -> &'static [&'static str] {
    match assistant {
        Assistant::Codex => &[
            "/Applications/ChatGPT.app/Contents/Resources/codex-cli/CodexCLI.app/Contents/MacOS/codex",
            "/Applications/Codex.app/Contents/Resources/codex",
        ],
        Assistant::Dsh => &["/Applications/DeepSeek Harness.app/Contents/Resources/runtime/cli/bin/dsh"],
        Assistant::Agy | Assistant::Qwen => &[],
    }
}

fn usual() -> Vec<PathBuf> {
    let home = env::home_dir().filter(|home| home.is_absolute()).unwrap_or_else(|| "/".into());
    let path = env::var_os("PATH").unwrap_or_default();
    let ours = env::split_paths(&path).filter(|folder| folder.is_absolute());
    let theirs = [
        ".local/bin",
        ".codex/packages/standalone/current/bin",
        "bin",
        ".bun/bin",
        ".volta/bin",
        ".npm-global/bin",
        "Library/pnpm",
    ];
    let theirs = theirs.iter().map(|folder| home.join(folder));
    theirs.chain(["/opt/homebrew/bin", "/usr/local/bin"].map(PathBuf::from)).chain(ours).collect()
}

fn runs(file: &Path) -> bool {
    let Ok(about) = fs::metadata(file) else { return false };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        // Where everybody may write, anybody could have put something else there.
        let is_ours = |about: &fs::Metadata| about.permissions().mode() & 0o002 == 0;
        let folder = file.parent().and_then(|folder| fs::metadata(folder).ok());
        about.is_file()
            && about.permissions().mode() & 0o111 != 0
            && is_ours(&about)
            && folder.is_some_and(|folder| is_ours(&folder))
    }
    #[cfg(not(unix))]
    about.is_file()
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn a_program_is_a_file_that_runs() {
        assert!(runs(Path::new("/bin/sh")));
        assert!(!runs(Path::new("/bin")));
        assert!(!runs(Path::new("/etc/hosts")));
        assert!(!runs(Path::new("/nowhere/codex")));
    }
}
