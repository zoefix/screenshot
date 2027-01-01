//! The captures on this computer: a folder for each, with the picture, what was done to it and a description.
//!
//! There is no index that could be wrong. While a capture is being written or deleted, its folder has a temporary name,
//! so it appears at once and complete, and vanishes in the same way. That is why any number of threads and processes can
//! work with the same history without knowing of each other.

mod cleaning;
mod entry;
mod files;
#[cfg(test)]
mod tests;
mod time;

use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};
use std::{error, fmt, fs};

use serde::de::DeserializeOwned;

pub use entry::HistoryEntry;

const ENTRY: &str = "entry.json";
const IMAGE: &str = "image.png";
const MARKS: &str = "marks.json";
const PREVIEWS: [&str; 2] = ["preview.png", "preview.jpg"];

/// The longest files the apps would write, in bytes.
const MAX_ENTRY: u64 = 1024 * 1024;
const MAX_MARKS: u64 = 64 * 1024 * 1024;

/// Nobody needs this long to write a single capture.
const WRITING: Duration = Duration::from_secs(60);

/// Why something was not changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HistoryError {
    /// No identifier, a size that no image has, or a preview that is no picture.
    Invalid,
    /// There is no such capture, or not any more.
    Missing,
    /// The disk is full.
    NoSpace,
    /// The system has refused it, with this number for the reason.
    Failed { code: Option<i32> },
}

impl fmt::Display for HistoryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid => formatter.write_str("this cannot be a capture"),
            Self::Missing => formatter.write_str("there is no such capture"),
            Self::NoSpace => formatter.write_str("the disk is full"),
            Self::Failed { code: Some(code) } => write!(formatter, "the system reports error {code}"),
            Self::Failed { code: None } => formatter.write_str("the system reports an error"),
        }
    }
}

impl error::Error for HistoryError {}

impl From<io::Error> for HistoryError {
    fn from(error: io::Error) -> Self {
        match error.kind() {
            ErrorKind::NotFound => Self::Missing,
            ErrorKind::StorageFull | ErrorKind::QuotaExceeded => Self::NoSpace,
            _ => Self::Failed { code: error.raw_os_error() },
        }
    }
}

#[derive(Debug, Clone)]
pub struct History {
    root: PathBuf,
}

impl History {
    /// The folder belongs to the history alone. It does not have to be there yet.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// All captures, the newest first. What is broken or comes from somewhere else is left out.
    pub fn entries(&self) -> Vec<HistoryEntry> {
        sorted(files::each(&self.folders(), read).into_iter().flatten().collect())
    }

    /// The last ones that are meant to stay, the newest first. Reads no more descriptions than it has to.
    pub fn recent(&self, count: usize) -> Vec<HistoryEntry> {
        let mut folders: Vec<_> = self.folders().into_iter().map(|folder| (files::created(&folder), folder)).collect();
        folders.sort_unstable();
        let entries = folders.iter().rev().filter_map(|(_, folder)| read(folder));
        sorted(entries.filter(|entry| !entry.is_temporary).take(count).collect())
    }

    pub fn entry(&self, id: &str) -> Option<HistoryEntry> {
        read(&self.folder(id).ok()?)
    }

    /// The picture as it was captured.
    pub fn image(&self, id: &str) -> Option<PathBuf> {
        Some(self.folder(id).ok()?.join(IMAGE))
    }

    /// The finished image in small, if there is one.
    pub fn preview(&self, id: &str) -> Option<PathBuf> {
        let folder = self.folder(id).ok()?;
        PREVIEWS.iter().map(|name| folder.join(name)).find(|file| files::is_file(file))
    }

    pub fn marks(&self, id: &str) -> Option<String> {
        files::read(&self.folder(id).ok()?.join(MARKS), MAX_MARKS)
    }

    /// Keeps a new capture, or nothing of it. The preview is a PNG or a JPEG.
    pub fn add(
        &self,
        entry: &HistoryEntry,
        image: &[u8],
        marks: Option<&str>,
        preview: Option<&[u8]>,
    ) -> Result<(), HistoryError> {
        let folder = self.root.join(identifier(&entry.id).ok_or(HistoryError::Invalid)?);
        let description = description(&folder, HistoryEntry { has_marks: marks.is_some(), ..entry.clone() })?;
        let preview = preview.map(named).transpose()?;
        let mut contents = [(IMAGE, image), (ENTRY, description.as_bytes())]
            .into_iter()
            .chain(marks.map(|marks| (MARKS, marks.as_bytes())))
            .chain(preview);

        let temporary = files::temporary(&folder);
        files::create_folder(&self.root, true)?;
        files::create_folder(&temporary, false)?;
        let result = contents
            .try_for_each(|(name, content)| fs::write(temporary.join(name), content))
            .and_then(|()| files::rename(&temporary, &folder));
        if result.is_err() {
            let _ = fs::remove_dir_all(&temporary);
        }
        Ok(result?)
    }

    /// Without marks the old ones go, but without a preview the old one stays, and so does a text that was recognized
    /// after somebody has read the entry.
    pub fn update(
        &self,
        entry: &HistoryEntry,
        marks: Option<&str>,
        preview: Option<&[u8]>,
    ) -> Result<(), HistoryError> {
        let folder = self.folder(&entry.id)?;
        let text = entry.text.clone().or_else(|| read(&folder)?.text);
        let description = description(&folder, HistoryEntry { text, has_marks: marks.is_some(), ..entry.clone() })?;
        let preview = preview.map(named).transpose()?;
        if let Some(marks) = marks {
            files::replace(&folder.join(MARKS), marks.as_bytes())?;
        }
        if let Some((name, content)) = preview {
            files::replace(&folder.join(name), content)?;
            for other in PREVIEWS.iter().filter(|&&other| other != name) {
                files::remove_file(&folder.join(other))?;
            }
        }
        files::replace(&folder.join(ENTRY), description.as_bytes())?;
        // Comes last: an entry that speaks of marks which nobody can find is taken for a broken one.
        if marks.is_none() {
            files::remove_file(&folder.join(MARKS))?;
        }
        Ok(())
    }

    /// Adds what was recognized in the image, and leaves everything else as it has become meanwhile.
    pub fn set_text(&self, id: &str, text: &str) -> Result<(), HistoryError> {
        let folder = self.folder(id)?;
        let entry = read(&folder).ok_or(HistoryError::Missing)?;
        let description = description(&folder, HistoryEntry { text: Some(text.to_owned()), ..entry })?;
        Ok(files::replace(&folder.join(ENTRY), description.as_bytes())?)
    }

    /// Deletes captures. It is fine if some of them are gone already. If one of the identifiers is none, nothing is
    /// deleted at all.
    pub fn remove(&self, ids: &[String]) -> Result<(), HistoryError> {
        let ids: Option<Vec<_>> = ids.iter().map(|id| identifier(id)).collect();
        let folders = ids.ok_or(HistoryError::Invalid)?.into_iter().map(|id| self.root.join(id));
        delete(folders.filter(|folder| files::is_folder(folder)))
    }

    /// Deletes all captures, even those that nobody can read, and what was never finished.
    pub fn remove_all(&self) -> Result<(), HistoryError> {
        if let Some(since) = SystemTime::now().checked_sub(WRITING) {
            files::remove_leftovers(&self.root, since);
        }
        delete(self.folders())
    }

    /// The bytes that all captures take up.
    pub fn size(&self) -> u64 {
        files::each(&self.folders(), files::size).into_iter().sum()
    }

    fn folder(&self, id: &str) -> Result<PathBuf, HistoryError> {
        let folder = self.root.join(identifier(id).ok_or(HistoryError::Invalid)?);
        if files::is_folder(&folder) { Ok(folder) } else { Err(HistoryError::Missing) }
    }

    fn folders(&self) -> Vec<PathBuf> {
        let is_capture = |name: &str| identifier(name).is_some_and(|id| id == name);
        files::folders(&self.root).filter(|folder| name(folder).is_some_and(is_capture)).collect()
    }
}

/// A UUID in capital letters. Nothing else ever becomes part of a path.
fn identifier(text: &str) -> Option<String> {
    let is_uuid = text.len() == 36
        && text.bytes().enumerate().all(|(index, byte)| match index {
            8 | 13 | 18 | 23 => byte == b'-',
            _ => byte.is_ascii_hexdigit(),
        });
    is_uuid.then(|| text.to_ascii_uppercase())
}

fn name(folder: &Path) -> Option<&str> {
    folder.file_name()?.to_str()
}

fn read(folder: &Path) -> Option<HistoryEntry> {
    parsed::<HistoryEntry>(folder)?.checked(name(folder)?)
}

/// As much of the description of a capture as somebody wants to know.
fn parsed<T: DeserializeOwned>(folder: &Path) -> Option<T> {
    serde_json::from_str(&files::read(&folder.join(ENTRY), MAX_ENTRY)?).ok()
}

/// The text of a description, for the capture that belongs in this folder.
fn description(folder: &Path, entry: HistoryEntry) -> Result<String, HistoryError> {
    let entry = name(folder).and_then(|id| entry.checked(id)).ok_or(HistoryError::Invalid)?;
    serde_json::to_string(&entry).map_err(|_| HistoryError::Invalid)
}

/// A preview and the name of its file. The first bytes tell what kind of picture it is.
fn named(preview: &[u8]) -> Result<(&'static str, &[u8]), HistoryError> {
    let [png, jpeg] = PREVIEWS;
    if preview.starts_with(b"\x89PNG\r\n\x1a\n") {
        Ok((png, preview))
    } else if preview.starts_with(b"\xFF\xD8\xFF") {
        Ok((jpeg, preview))
    } else {
        Err(HistoryError::Invalid)
    }
}

fn sorted(mut entries: Vec<HistoryEntry>) -> Vec<HistoryEntry> {
    entries.sort_unstable_by(|first, second| second.date.cmp(&first.date).then_with(|| first.id.cmp(&second.id)));
    entries
}

/// Deletes as many folders as possible and reports the first failure.
fn delete(folders: impl IntoIterator<Item = PathBuf>) -> Result<(), HistoryError> {
    let results = folders.into_iter().map(|folder| files::remove_folder(&folder));
    Ok(results.fold(Ok(()), Result::and)?)
}
