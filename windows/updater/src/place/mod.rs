//! Puts a new version in the place of the installed one.
//!
//! The setup unpacks the new version into a folder of its own next to the installed one. Nothing of that one is touched
//! before the new one is complete. From then on there are only renames within the folder of the app, which need neither
//! time nor space, and take the old version to another folder. When one of them does not work, all before it are
//! undone. The old version stays there until the setup has done the rest of its work, and comes back if that fails.

mod contents;

use std::collections::BTreeSet;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant};

use contents::{Contents, locate};

/// What people start.
pub const PROGRAM: &str = "Screenshot.exe";

/// The version that is about to be installed. `Setup.iss` unpacks it there.
const NEW: &str = "Screenshot.new";
/// The one that was there before.
const OLD: &str = "Screenshot.old";

/// The folder of the app.
#[derive(Debug, Clone)]
pub struct Place {
    app: PathBuf,
    /// How long to try again while somebody else, like a virus scanner, looks at a file.
    patience: Duration,
}

impl Place {
    pub fn new(app: &Path, patience: Duration) -> Self {
        Self { app: app.to_owned(), patience }
    }

    fn new_version(&self) -> PathBuf {
        self.app.join(NEW)
    }

    fn old_version(&self) -> PathBuf {
        self.app.join(OLD)
    }

    /// Whether files of the installed version have moved, and it can still come back.
    pub fn is_replaced(&self) -> bool {
        self.old_version().exists()
    }

    /// Somebody has pulled the plug in the middle of `replace`.
    pub fn is_torn(&self) -> bool {
        self.is_replaced() && self.new_version().exists()
    }

    /// Clears away what an earlier setup has left, so that the next one can unpack its version.
    pub fn prepare(&self) -> io::Result<()> {
        if self.is_torn() {
            self.restore()?
        } else {
            self.discard()?
        }
        self.remove(&self.new_version())
    }

    /// The new version becomes the installed one. After an error everything is as it was before.
    pub fn replace(&self) -> io::Result<()> {
        let next = Contents::read(&self.new_version())?;
        if !next.is_complete(&self.new_version()) {
            return Err(io::Error::new(ErrorKind::InvalidData, "a file of the new version is missing"));
        }
        let installed = Contents::read(&self.app).unwrap_or_default();
        let (new, old) = (next.parts(), installed.parts());
        // The same name in other letters is the same file.
        let retired = old.iter().filter(|part| !new.iter().any(|next| next.eq_ignore_ascii_case(part)));
        let mut parts: Vec<&str> = new.iter().chain(retired).copied().collect();
        // The program is the last: whatever happens before, the old one still starts, and gets the next update.
        parts.sort_by_key(|&part| part == PROGRAM);
        fs::create_dir(self.old_version())?;
        let all = parts.into_iter().try_for_each(|part| self.exchange(part));
        // It is empty by now. That it is gone is how everybody knows that nothing is missing.
        let result = all.and_then(|()| self.remove(&self.new_version()));
        if result.is_err() {
            self.restore()?;
        }
        result
    }

    /// Where a part is when it is installed, in the old version, and in the new one.
    fn places(&self, part: &str) -> [PathBuf; 3] {
        [self.app.join(part), self.old_version().join(part), self.new_version().join(part)]
    }

    fn exchange(&self, part: &str) -> io::Result<()> {
        let [here, old, new] = self.places(part);
        // One file takes the place of another in a single step, so that it is never missing. The old one lives on under
        // its second name.
        if here.is_file() && new.is_file() && fs::hard_link(&here, &old).is_ok() {
            return self.rename(&new, &here);
        }
        if here.exists() {
            self.rename(&here, &old)?;
        }
        if new.exists() { self.rename(&new, &here) } else { Ok(()) }
    }

    /// Brings the old version back, and removes the new one. If there was none before, nothing is left. Where each part
    /// is says what there is still to do, so this can be interrupted as well, and begun again.
    pub fn restore(&self) -> io::Result<()> {
        let (old, new) = (self.old_version(), self.new_version());
        if old.exists() {
            fs::create_dir_all(&new)?;
            // Wherever it is now. As it goes back last, it cannot be mistaken for the list of the old version.
            let next = Contents::read(&new).or_else(|_| Contents::read(&self.app)).unwrap_or_default();
            let all: BTreeSet<String> =
                names(&old)?.into_iter().chain(next.parts().into_iter().map(str::to_owned)).collect();
            let (list, others): (Vec<_>, Vec<_>) = all.iter().partition(|&part| part == Contents::NAME);
            // One part that does not move is no reason to give up the others.
            let mut result = Ok(());
            for part in others {
                result = result.and(self.bring_back(part));
            }
            result.and_then(|()| list.into_iter().try_for_each(|part| self.bring_back(part)))?;
            // Without the old one, what is left of the new one can be deleted at any time.
            self.remove(&old)?;
        }
        self.remove(&new)?;
        // Only goes if it is empty.
        let _ = fs::remove_dir(&self.app);
        Ok(())
    }

    fn bring_back(&self, part: &str) -> io::Result<()> {
        let [here, old, new] = self.places(part);
        if here.exists() {
            // It has never left, even if it has got a second name.
            if new.exists() {
                return Ok(());
            }
            self.rename(&here, &new)?;
        }
        if old.exists() { self.rename(&old, &here) } else { Ok(()) }
    }

    /// Deletes the old version. What its list does not have belongs to somebody, so it goes back to where it was.
    pub fn discard(&self) -> io::Result<()> {
        let old = self.old_version();
        // As long as a new version is on its way, the old one may still be needed.
        if !old.exists() || self.new_version().exists() {
            return Ok(());
        }
        let lists = [Contents::read(&old).unwrap_or_default(), Contents::read(&self.app).unwrap_or_default()];
        let mut all = files(&old)?;
        // Without its list nobody could go on with this later.
        all.sort_by_key(|file| file == Contents::NAME);
        for file in all {
            let kept = locate(&old, &file);
            if lists.iter().any(|list| list.has(&file)) {
                self.patiently(|| fs::remove_file(&kept))?;
            } else {
                let here = free(&locate(&self.app, &file));
                here.parent().map_or(Ok(()), fs::create_dir_all)?;
                self.rename(&kept, &here)?;
            }
        }
        remove_empty(&old)
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.patiently(|| fs::rename(from, to))
    }

    /// Deletes a folder that has only what a setup has put there.
    fn remove(&self, folder: &Path) -> io::Result<()> {
        self.patiently(|| match fs::remove_dir_all(folder) {
            Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
            result => result,
        })
    }

    fn patiently(&self, mut work: impl FnMut() -> io::Result<()>) -> io::Result<()> {
        let deadline = Instant::now() + self.patience;
        loop {
            match work() {
                Err(_) if Instant::now() < deadline => sleep(Duration::from_millis(100)),
                result => return result,
            }
        }
    }
}

fn names(folder: &Path) -> io::Result<Vec<String>> {
    fs::read_dir(folder)?.map(|entry| Ok(entry?.file_name().to_string_lossy().into_owned())).collect()
}

/// All files below a folder, the way a list names them. A link to another folder counts as a file, and nobody looks
/// into it.
fn files(folder: &Path) -> io::Result<Vec<String>> {
    let mut all = Vec::new();
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if entry.file_type()?.is_dir() {
            all.extend(files(&entry.path())?.into_iter().map(|file| format!("{name}\\{file}")));
        } else {
            all.push(name);
        }
    }
    Ok(all)
}

/// The same path, or one next to it if there is a file already.
fn free(path: &Path) -> PathBuf {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let (mut free, mut number) = (path.to_owned(), 1);
    while free.exists() {
        number += 1;
        free.set_file_name(format!("{number} {name}"));
    }
    free
}

/// Deletes a folder unless there is still a file somewhere in it.
fn remove_empty(folder: &Path) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            remove_empty(&entry.path())?;
        }
    }
    fs::remove_dir(folder)
}

#[cfg(test)]
mod tests;
