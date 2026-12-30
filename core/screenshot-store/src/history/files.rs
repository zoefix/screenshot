//! What the history does with files. None of this follows links: they lead to something that is not ours.

use std::fs::{self, DirBuilder, Metadata};
use std::io::{self, ErrorKind};
use std::num::NonZero;
use std::panic;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::SystemTime;
use std::{process, thread};

/// What the names of files and folders begin with that are not complete yet, or not any more.
const TEMPORARY: &str = ".temporary-";

/// More would mostly wait for the disk.
const MAX_WORKERS: usize = 8;

/// The least number of folders that are worth a thread.
const SHARE: usize = 128;

/// Makes a folder that nobody but the user can look into.
pub(super) fn create_folder(folder: &Path, with_parents: bool) -> io::Result<()> {
    let mut builder = DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut builder, 0o700);
    builder.recursive(with_parents).create(folder)
}

pub(super) fn is_folder(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|file| file.is_dir())
}

pub(super) fn is_file(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|file| file.is_file())
}

/// The folders in a folder, in no order.
pub(super) fn folders(root: &Path) -> impl Iterator<Item = PathBuf> {
    let entries = fs::read_dir(root).into_iter().flatten().flatten();
    entries.filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir())).map(|entry| entry.path())
}

/// The bytes of all files in a folder.
pub(super) fn size(folder: &Path) -> u64 {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    entries.filter_map(|entry| entry.metadata().ok()).filter(Metadata::is_file).map(|file| file.len()).sum()
}

pub(super) fn modified(path: &Path) -> Option<SystemTime> {
    fs::symlink_metadata(path).and_then(|file| file.modified()).ok()
}

/// When a folder was made, or changed last where the system does not know that.
pub(super) fn created(path: &Path) -> Option<SystemTime> {
    fs::symlink_metadata(path).and_then(|file| file.created().or_else(|_| file.modified())).ok()
}

/// The text in a file, unless it is longer than any the apps would write.
pub(super) fn read(path: &Path, limit: u64) -> Option<String> {
    let file = fs::symlink_metadata(path).ok()?;
    if file.is_file() && file.len() <= limit { fs::read_to_string(path).ok() } else { None }
}

/// Puts a file in the place of an older one, so that nobody ever reads half of it.
pub(super) fn replace(path: &Path, content: &[u8]) -> io::Result<()> {
    static NUMBER: AtomicU64 = AtomicU64::new(0);
    let number = NUMBER.fetch_add(1, Ordering::Relaxed);
    let temporary = path.with_file_name(format!("{TEMPORARY}{}-{number}", process::id()));
    let result = fs::write(&temporary, content).and_then(|()| rename(&temporary, path));
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

/// It is fine if there is no such file.
pub(super) fn remove_file(path: &Path) -> io::Result<()> {
    unless_missing(patiently(|| fs::remove_file(path)))
}

/// Gives a file or a folder another name.
pub(super) fn rename(path: &Path, name: &Path) -> io::Result<()> {
    patiently(|| fs::rename(path, name))
}

/// Deletes a folder with everything in it. It gets another name first, so that nobody ever sees half of it. If somebody
/// else was faster, that is fine as well.
pub(super) fn remove_folder(folder: &Path) -> io::Result<()> {
    let hidden = temporary(folder);
    let folder = if rename(folder, &hidden).is_ok() { hidden.as_path() } else { folder };
    unless_missing(patiently(|| fs::remove_dir_all(folder)))
}

/// Windows refuses to touch what somebody else has open, be it only for a moment. So this tries again for a while.
fn patiently(work: impl Fn() -> io::Result<()>) -> io::Result<()> {
    #[cfg(windows)]
    for _ in 0..50 {
        const IN_USE: i32 = 32;
        match work() {
            Err(error) if error.kind() == ErrorKind::PermissionDenied || error.raw_os_error() == Some(IN_USE) => {
                thread::sleep(std::time::Duration::from_millis(10));
            }
            result => return result,
        }
    }
    work()
}

fn unless_missing(result: io::Result<()>) -> io::Result<()> {
    match result {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        result => result,
    }
}

/// Where a folder is while it is written or deleted.
pub(super) fn temporary(folder: &Path) -> PathBuf {
    let name = folder.file_name().unwrap_or_default().to_string_lossy();
    folder.with_file_name(format!("{TEMPORARY}{name}"))
}

/// Deletes the temporary folders that nobody has touched since then: the app came to a sudden end.
pub(super) fn remove_leftovers(root: &Path, since: SystemTime) {
    let is_leftover = |folder: &PathBuf| {
        let is_temporary = folder.file_name().is_some_and(|name| name.to_string_lossy().starts_with(TEMPORARY));
        is_temporary && modified(folder).is_some_and(|modified| modified < since)
    };
    for folder in folders(root).filter(is_leftover) {
        let _ = fs::remove_dir_all(folder);
    }
}

/// Does something with every folder and returns the results in the same order. Most of the time goes into waiting for the
/// disk, so many are handled at once.
pub(super) fn each<T: Send>(folders: &[PathBuf], work: impl Fn(&Path) -> T + Sync) -> Vec<T> {
    let work = &|folders: &[PathBuf]| folders.iter().map(|folder| work(folder)).collect::<Vec<T>>();
    let workers = thread::available_parallelism().map_or(1, NonZero::get).min(MAX_WORKERS);
    let share = folders.len().div_ceil(workers).max(SHARE);
    if folders.len() <= share {
        return work(folders);
    }
    thread::scope(|scope| {
        let workers: Vec<_> = folders.chunks(share).map(|folders| scope.spawn(move || work(folders))).collect();
        let results = workers.into_iter().map(|worker| match worker.join() {
            Ok(results) => results,
            Err(reason) => panic::resume_unwind(reason),
        });
        results.flatten().collect()
    })
}
