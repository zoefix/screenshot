//! The usual folders and the `PATH`, which is the same for all programs on Windows. What npm installs is a small file of commands that
//! starts a script. That would go through a shell, which takes some letters in an argument for orders, so the script itself is looked
//! up.

use std::ffi::OsStr;
use std::path::{Component, Path, PathBuf, Prefix};
use std::{env, fs};

use crate::Assistant;

/// Of a file of commands, in bytes. None that only starts something has more.
const LONGEST: u64 = 16 << 10;
/// Where apps of this kind keep their scripts.
const ARCHIVE: &str = "app.asar";

pub(super) fn find(assistant: Assistant) -> Option<PathBuf> {
    let name = assistant.command();
    apps(assistant).or_else(|| folders().iter().find_map(|folder| within(folder, name)))
}

/// Those that bring along what runs them.
fn apps(assistant: Assistant) -> Option<PathBuf> {
    let local = variable("LOCALAPPDATA")?;
    match assistant {
        Assistant::Qwen => {
            let script = local.join(r"qwen-code\qwen-code\lib\cli-entry.js");
            script.is_file().then_some(script)
        }
        // The script is inside an archive, which only the app itself can look into.
        Assistant::Dsh => {
            let archive = local.join(r"Programs\DeepSeek Harness\resources").join(ARCHIVE);
            let script = archive.join(r"dsh\node_modules\@deepseek-ai\dsh-desktop-host\lib\cli.js");
            archive.is_file().then_some(script)
        }
        Assistant::Codex | Assistant::Agy => None,
    }
}

/// What runs a script: the program, and whether that is an app that has to be told to do nothing else.
pub(in crate::process) fn runner(script: &Path) -> Option<(PathBuf, bool)> {
    let archive = script.ancestors().find(|folder| folder.file_name() == Some(OsStr::new(ARCHIVE)));
    if let Some(app) = archive.and_then(|archive| archive.parent()?.parent()) {
        let program = app.join("DeepSeek Harness.exe");
        return program.is_file().then_some((program, true));
    }
    // `npm\node_modules\<name>\…` is next to `npm\node.exe`, if there is one, and `lib\<name>.js` to `node\node.exe`.
    let modules = script.ancestors().find(|folder| folder.file_name() == Some(OsStr::new("node_modules")));
    let beside = modules.and_then(Path::parent).map(Path::to_owned);
    let within = script.parent().and_then(Path::parent).map(|folder| folder.join("node"));
    let own = variable("ProgramFiles").map(|folder| folder.join("nodejs"));
    let theirs = variable("LOCALAPPDATA").map(|folder| folder.join("Programs").join("nodejs"));
    let all = [within, beside, own, theirs].into_iter().flatten().chain(folders());
    all.map(|folder| folder.join("node.exe")).find(|file| file.is_file()).map(|node| (node, false))
}

fn variable(name: &str) -> Option<PathBuf> {
    env::var_os(name).map(PathBuf::from).filter(|folder| is_ours(folder))
}

fn folders() -> Vec<PathBuf> {
    let home = env::home_dir().filter(|home| is_ours(home));
    let (local, roaming) = (variable("LOCALAPPDATA"), variable("APPDATA"));
    let under = |base: &Option<PathBuf>, parts: &[&str]| {
        base.iter().flat_map(|base| parts.iter().map(|part| base.join(part)).collect::<Vec<_>>()).collect::<Vec<_>>()
    };
    let mut all =
        under(&home, &[r".local\bin", r".codex\packages\standalone\current\bin", r".bun\bin", r"scoop\shims"]);
    all.extend(under(&roaming, &["npm"]));
    let links = [r"Programs\OpenAI\Codex\bin", r"agy\bin", r"Microsoft\WinGet\Links", r"Volta\bin", "pnpm"];
    all.extend(under(&local, &links));
    let path = env::var_os("PATH").unwrap_or_default();
    all.extend(env::split_paths(&path).filter(|folder| is_ours(folder)));
    all
}

/// On a disk of this computer, and the same wherever this program runs.
fn is_ours(folder: &Path) -> bool {
    let is_disk = match folder.components().next() {
        Some(Component::Prefix(prefix)) => matches!(prefix.kind(), Prefix::Disk(_) | Prefix::VerbatimDisk(_)),
        _ => false,
    };
    is_disk && folder.is_absolute()
}

fn within(folder: &Path, name: &str) -> Option<PathBuf> {
    let program = folder.join(format!("{name}.exe"));
    if program.is_file() {
        return Some(program);
    }
    let commands = folder.join(format!("{name}.cmd"));
    let about = fs::metadata(&commands).ok().filter(|about| about.is_file() && about.len() <= LONGEST);
    about.and_then(|_| script(folder, &fs::read_to_string(&commands).ok()?))
}

/// What a file of commands starts: `"%dp0%\node_modules\@openai\codex\bin\codex.js" %*`.
fn script(folder: &Path, commands: &str) -> Option<PathBuf> {
    let parts = commands.split('"').filter_map(|part| {
        let rest =
            part.strip_prefix(r"%dp0%\").or_else(|| part.strip_prefix(r"%~dp0\")).or(part.strip_prefix("%~dp0"))?;
        let file = Path::new(rest);
        let kind = file.extension()?.to_str()?;
        let is_plain = file.components().all(|part| matches!(part, Component::Normal(_) | Component::ParentDir));
        (is_plain && ["js", "mjs", "cjs", "exe"].contains(&kind) && !rest.contains('%')).then(|| folder.join(file))
    });
    // The first one may be the program that runs the script.
    let is_runner = |file: &PathBuf| file.file_name().is_some_and(|name| name.eq_ignore_ascii_case("node.exe"));
    parts.filter(|file| !is_runner(file)).find(|file| file.is_file())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What npm writes.
    const COMMANDS: &str = r#"@ECHO off
GOTO start
:find_dp0
SET dp0=%~dp0
EXIT /b
:start
SETLOCAL
CALL :find_dp0

IF EXIST "%dp0%\node.exe" (
  SET "_prog=%dp0%\node.exe"
) ELSE (
  SET "_prog=node"
  SET PATHEXT=%PATHEXT:;.JS;=;%
)

endLocal & goto #_undefined_# 2>NUL || title %COMSPEC% & "%_prog%"  "%dp0%\node_modules\@openai\codex\bin\codex.js" %*
"#;

    #[test]
    fn a_file_of_commands_leads_to_its_script() {
        let folder = env::temp_dir().join(format!("find-{}", std::process::id()));
        let file = folder.join(r"node_modules\@openai\codex\bin\codex.js");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(folder.join("codex.cmd"), COMMANDS).unwrap();
        assert_eq!(within(&folder, "codex"), None, "there is no such script");
        fs::write(&file, "").unwrap();
        assert_eq!(within(&folder, "codex"), Some(file.clone()));
        fs::write(folder.join("node.exe"), "").unwrap();
        assert_eq!(within(&folder, "codex"), Some(file.clone()), "and not to the one that runs it");
        assert_eq!(runner(&file), Some((folder.join("node.exe"), false)));
        fs::write(folder.join("codex.exe"), "").unwrap();
        assert_eq!(within(&folder, "codex"), Some(folder.join("codex.exe")));
        assert_eq!(within(&folder, "qwen"), None);
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn some_bring_along_what_runs_them() {
        let folder = env::temp_dir().join(format!("runner-{}", std::process::id()));
        let (script, node) = (folder.join(r"lib\cli-entry.js"), folder.join(r"node\node.exe"));
        let (app, inside) = (folder.join("DeepSeek Harness.exe"), folder.join(r"resources\app.asar\dsh\lib\cli.js"));
        for file in [&script, &node] {
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, "").unwrap();
        }
        assert_eq!(runner(&script), Some((node, false)));
        assert_eq!(runner(&inside), None);
        fs::write(&app, "").unwrap();
        assert_eq!(runner(&inside), Some((app, true)));
        let _ = fs::remove_dir_all(&folder);
    }

    #[test]
    fn only_disks_of_this_computer() {
        for (folder, is_fine) in [
            (r"C:\tools", true),
            (r"\\server\share\tools", false),
            (r"tools", false),
            (r"\tools", false),
            (r"C:tools", false),
            (r"\\?\UNC\server\share", false),
        ] {
            assert_eq!(is_ours(Path::new(folder)), is_fine, "{folder}");
        }
    }
}
