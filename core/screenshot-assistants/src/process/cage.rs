//! What an assistant does on its own, without anybody having asked it for that, must not reach what belongs to the user.

#[cfg(not(windows))]
use std::env;
use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

/// What to start so that `program` can change nothing but what is in `ours`, and what it puts aside where the system
/// has a place for that. Neither may lead to the home of the user, nor to `file`, which belongs to them as well. It can
/// still read.
pub(crate) fn command(program: &Path, args: &[&str], ours: &Path, file: &Path) -> io::Result<(PathBuf, Vec<OsString>)> {
    #[cfg(windows)]
    {
        let args: Vec<_> = args.iter().map(std::ffi::OsStr::new).collect();
        let _ = file;
        super::keeper::open_to_all(ours, true)?;
        super::keeper::kept(program, &args, true)
    }
    #[cfg(not(windows))]
    shut_in(program, args, ours, file)
}

#[cfg(not(windows))]
fn shut_in(program: &Path, args: &[&str], ours: &Path, file: &Path) -> io::Result<(PathBuf, Vec<OsString>)> {
    let args = args.iter().map(OsString::from);
    if !cfg!(target_os = "macos") {
        return Ok((program.into(), args.collect()));
    }
    let user = env::home_dir().ok_or(io::ErrorKind::NotFound)?;
    let all = rules(ours, &user, file, &env::temp_dir())?.into_iter().chain([program.into()]).chain(args);
    Ok(("/usr/bin/sandbox-exec".into(), all.collect()))
}

/// The rules are about real places: a link in one of these paths would make them mean nothing.
#[cfg(not(windows))]
fn rules(ours: &Path, user: &Path, file: &Path, temp: &Path) -> io::Result<Vec<OsString>> {
    let kept = file.canonicalize().unwrap_or_else(|_| file.into());
    let theirs = kept.parent().ok_or(io::ErrorKind::NotFound)?;
    let real = |place: &Path| place.canonicalize().unwrap_or_else(|_| place.into());
    let places = [
        ("TEMP", real(temp)),
        ("HOME", user.canonicalize()?),
        ("THEIRS", real(theirs)),
        ("OURS", ours.canonicalize()?),
    ];
    let mut args = Vec::new();
    for (name, place) in places {
        let mut define = OsString::from(format!("{name}="));
        define.push(place);
        args.extend(["-D".into(), define]);
    }
    args.extend(["-p".into(), include_str!("cage.sb").into()]);
    Ok(args)
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use std::fs;

    use super::*;
    use crate::process::remove;

    #[test]
    fn what_belongs_to_the_user_stays_as_it_is() {
        let folder = env::temp_dir().join(format!("cage-{}", std::process::id()));
        let (user, elsewhere, temp) = (folder.join("user"), folder.join("elsewhere"), folder.join("temp"));
        let ours = user.join("work/assistant");
        for place in [&ours, &user.join(".assistant"), &elsewhere, &temp] {
            fs::create_dir_all(place).unwrap();
        }
        fs::write(user.join("notes"), "theirs").unwrap();
        fs::write(elsewhere.join("key"), "theirs").unwrap();
        // Some people keep such files somewhere else, and only a link to them here.
        std::os::unix::fs::symlink(elsewhere.join("key"), user.join(".assistant/key")).unwrap();
        std::os::unix::fs::symlink(&user, folder.join("link")).unwrap();
        let link = folder.join("link");
        let does = |script: &str| {
            let mut command = std::process::Command::new("/usr/bin/sandbox-exec");
            command.args(rules(&link.join("work/assistant"), &link, &link.join(".assistant/key"), &temp).unwrap());
            command.args(["/bin/sh", "-c", script]).current_dir(&folder).output().unwrap().status.success()
        };
        for script in [
            "echo x > user/notes",
            "rm user/notes",
            "echo x > elsewhere/key",
            "mv elsewhere/key user/work/assistant/",
            "rm user/.assistant/key",
            "mkdir user/.assistant/new",
            "echo x > beside",
        ] {
            assert!(!does(script), "{script}");
        }
        let allowed =
            "cat user/.assistant/key && echo x > user/work/assistant/mine && echo x > temp/aside && echo x > /dev/null";
        assert!(does(allowed), "it can read, and write what is its own");
        let kept = [user.join("notes"), user.join(".assistant/key")].map(|file| fs::read_to_string(file).unwrap());
        assert_eq!(kept, ["theirs", "theirs"]);
        remove(&folder);
    }
}
