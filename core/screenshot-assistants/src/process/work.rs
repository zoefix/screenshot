use std::path::{Path, PathBuf};
use std::{env, fs, io, process};

use super::folder::{private, remove};

const NAME: &str = "screenshot-assistants-";

/// A folder that belongs to this process alone, and goes with it. Assistants begin in an empty folder inside it, and
/// have a home there instead of that of the user.
#[derive(Debug)]
pub struct Work(PathBuf);

impl Work {
    pub fn new() -> io::Result<Self> {
        // Links would make the rules about places mean nothing.
        let place = plain(env::temp_dir().canonicalize()?);
        sweep(&place);
        let folder = place.join(format!("{NAME}{}", process::id()));
        // Whatever is there already is not ours.
        remove(&folder);
        private(&folder)?;
        Ok(Self(folder))
    }

    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Work {
    fn drop(&mut self) {
        remove(&self.0);
    }
}

/// Windows begins real places with something that hardly any program understands.
fn plain(place: PathBuf) -> PathBuf {
    let rest = place.to_str().and_then(|text| text.strip_prefix(r"\\?\")).filter(|rest| !rest.starts_with("UNC"));
    rest.map(PathBuf::from).unwrap_or(place)
}

/// What is left of processes that came to a sudden end.
fn sweep(place: &Path) {
    for entry in fs::read_dir(place).into_iter().flatten().flatten() {
        let number = entry.file_name().to_str().and_then(|name| name.strip_prefix(NAME)?.parse().ok());
        if number.is_some_and(|number| !is_running(number)) {
            remove(&entry.path());
        }
    }
}

#[cfg(unix)]
fn is_running(process: u32) -> bool {
    // Asks the system for nothing but whether there is one.
    let mut kill = process::Command::new("/bin/kill");
    kill.args(["-0", &process.to_string()]).stderr(process::Stdio::null()).status().is_ok_and(|status| status.success())
}

#[cfg(windows)]
use super::keeper::is_running;

#[cfg(not(any(unix, windows)))]
fn is_running(_process: u32) -> bool {
    true
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::process::writable;

    #[test]
    fn it_goes_with_its_process_or_with_the_next_one() {
        let place = env::temp_dir().join(format!("work-test-{}", process::id()));
        private(&place).unwrap();
        // There is always a first process, and never one of this number.
        let (alive, dead, other) = ("1", "4194999", "x");
        for name in [alive, dead, other] {
            private(&place.join(format!("{NAME}{name}")).join("home")).unwrap();
        }
        // As AGY's was when its process came to a sudden end.
        let (home, elsewhere) = (place.join(format!("{NAME}{dead}")).join("home"), place.join("elsewhere"));
        private(&elsewhere).unwrap();
        writable(&elsewhere, false).unwrap();
        std::os::unix::fs::symlink(&elsewhere, home.join("link")).unwrap();
        private(&home.join("closed")).unwrap();
        writable(&home.join("closed"), false).unwrap();
        writable(&home, false).unwrap();
        sweep(&place);
        assert!(fs::metadata(&elsewhere).unwrap().permissions().readonly(), "what a link leads to stays as it is");
        let is_there = |name| place.join(format!("{NAME}{name}")).exists();
        // Whoever may not ask about a process cannot tell either, so that one may stay or go.
        assert_eq!([is_there(dead), is_there(other)], [false, true]);
        remove(&place);

        let work = Work::new().unwrap();
        let path = work.path().to_owned();
        assert!(path.is_dir());
        drop(work);
        assert!(!path.exists());
    }
}
