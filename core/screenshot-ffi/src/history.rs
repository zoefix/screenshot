//! The captures that are kept on this computer, exported through UniFFI.
//!
//! The entry and the error belong to `screenshot-store`. Their declarations are repeated here only to describe them to
//! UniFFI.

use std::path::PathBuf;
use std::time::SystemTime;

use screenshot_store::{HistoryEntry, HistoryError};

/// A capture. What its kind and its style are called is the business of the app.
#[uniffi::remote(Record)]
pub struct HistoryEntry {
    /// A UUID.
    pub id: String,
    pub date: SystemTime,
    pub kind: String,
    pub app_name: Option<String>,
    /// The identifiers of all apps that can be seen. Nothing for captures of versions that did not write it down.
    pub apps: Option<Vec<String>>,
    /// Pixels.
    pub width: u32,
    pub height: u32,
    /// Pixels per point.
    pub scale: f64,
    /// The image has the transparent corners of its window already.
    pub is_shaped: bool,
    pub style: String,
    pub has_marks: bool,
    /// What is written in the image, if the user wants to search for it.
    pub text: Option<String>,
    /// Only here while somebody works with it: the user does not want a history.
    pub is_temporary: bool,
}

/// Why something was not changed.
#[uniffi::remote(Error)]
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

/// The captures in a folder, each in one of its own. Any number of threads and processes may use them at the same time.
#[derive(Debug, uniffi::Object)]
pub struct History {
    captures: screenshot_store::History,
}

#[uniffi::export]
impl History {
    /// The folder belongs to the history alone. It does not have to be there yet.
    #[uniffi::constructor]
    pub fn new(root: String) -> Self {
        Self { captures: screenshot_store::History::new(root) }
    }

    /// All captures, the newest first. What is broken or comes from somewhere else is left out.
    pub fn entries(&self) -> Vec<HistoryEntry> {
        self.captures.entries()
    }

    /// The last ones that are meant to stay, the newest first. Fast enough for a menu.
    pub fn recent(&self, count: u32) -> Vec<HistoryEntry> {
        self.captures.recent(count as usize)
    }

    pub fn entry(&self, id: &str) -> Option<HistoryEntry> {
        self.captures.entry(id)
    }

    /// The path of the picture as it was captured.
    pub fn image(&self, id: &str) -> Option<String> {
        self.captures.image(id).and_then(text)
    }

    /// The path of the finished image in small, if there is one.
    pub fn preview(&self, id: &str) -> Option<String> {
        self.captures.preview(id).and_then(text)
    }

    pub fn marks(&self, id: &str) -> Option<String> {
        self.captures.marks(id)
    }

    /// Keeps a new capture, or nothing of it. The preview is a PNG or a JPEG, and an empty one is none.
    pub fn add(
        &self,
        entry: &HistoryEntry,
        image: &[u8],
        marks: Option<String>,
        preview: &[u8],
    ) -> Result<(), HistoryError> {
        self.captures.add(entry, image, marks.as_deref(), some(preview))
    }

    /// Without marks the old ones go, but with an empty preview the old one stays, and so does a text that was
    /// recognized after somebody has read the entry.
    pub fn update(&self, entry: &HistoryEntry, marks: Option<String>, preview: &[u8]) -> Result<(), HistoryError> {
        self.captures.update(entry, marks.as_deref(), some(preview))
    }

    /// Adds what was recognized in the image, and leaves everything else as it is.
    pub fn set_text(&self, id: &str, text: &str) -> Result<(), HistoryError> {
        self.captures.set_text(id, text)
    }

    /// Deletes captures. It is fine if some of them are gone already.
    pub fn remove(&self, ids: Vec<String>) -> Result<(), HistoryError> {
        self.captures.remove(&ids)
    }

    pub fn remove_all(&self) -> Result<(), HistoryError> {
        self.captures.remove_all()
    }

    /// The captures that `clean` would delete now, except for temporary ones, which nobody gets to see.
    pub fn outdated(&self, days: u32, gigabytes: u32) -> Vec<String> {
        self.captures.outdated(days, gigabytes)
    }

    /// Deletes captures that are older than so many days, and then the oldest ones for as long as all of them together
    /// take up more than so many gigabytes. 0 means that there is no limit. The newest one never goes for its size.
    /// Temporary ones go after a day. Returns how many captures went.
    pub fn clean(&self, days: u32, gigabytes: u32) -> u32 {
        u32::try_from(self.captures.clean(days, gigabytes)).unwrap_or(u32::MAX)
    }

    /// The bytes that all captures take up.
    pub fn size(&self) -> u64 {
        self.captures.size()
    }
}

/// A path that came in as text goes out as text.
fn text(path: PathBuf) -> Option<String> {
    path.into_os_string().into_string().ok()
}

fn some(content: &[u8]) -> Option<&[u8]> {
    (!content.is_empty()).then_some(content)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{env, fs, process};

    #[test]
    fn the_interface_leads_to_the_crate() {
        let root = env::temp_dir().join(format!("screenshot-ffi-history-{}", process::id()));
        let history = History::new(text(root.clone()).unwrap());
        let entry = HistoryEntry {
            id: "0A1B2C3D-0000-4000-8000-000000000001".into(),
            date: SystemTime::UNIX_EPOCH,
            kind: "display".into(),
            app_name: None,
            apps: Some(Vec::new()),
            width: 3,
            height: 2,
            scale: 1.0,
            is_shaped: false,
            style: "plain".into(),
            has_marks: false,
            text: None,
            is_temporary: false,
        };
        history.add(&entry, b"pixels", Some("marks".into()), b"").unwrap();
        assert_eq!(fs::read(history.image(&entry.id).unwrap()).unwrap(), b"pixels");
        assert_eq!((history.preview(&entry.id), history.marks(&entry.id)), (None, Some("marks".into())));
        history.update(&entry, None, b"\xFF\xD8\xFF").unwrap();
        history.set_text(&entry.id, "Hi").unwrap();
        assert!(history.preview(&entry.id).is_some() && history.size() > 6);
        assert_eq!(history.recent(1), [HistoryEntry { text: Some("Hi".into()), ..entry.clone() }]);
        assert_eq!(history.add(&entry, b"", None, b"?"), Err(HistoryError::Invalid));
        assert_eq!((history.outdated(1, 0), history.clean(1, 0)), (vec![entry.id.clone()], 1));
        history.remove(vec![entry.id]).unwrap();
        history.remove_all().unwrap();
        assert!(history.entries().is_empty());
        fs::remove_dir_all(root).unwrap();
    }
}
