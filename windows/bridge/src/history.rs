//! The captures that are kept on this computer, for the windows that show them.

use std::path::{Path, PathBuf};

use screenshot_model::MarkDocument;
use screenshot_store::{History, HistoryEntry};
use serde::{Deserialize, Serialize};

use crate::reply::{Answer, Problem, answer};

/// What can be asked. `root` is the folder of the history, which does not have to be there yet.
#[derive(Debug, Deserialize)]
#[serde(tag = "call", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum Call {
    /// All captures, the newest first.
    Entries {
        root: PathBuf,
    },
    /// One of them, or null.
    Entry {
        root: PathBuf,
        id: String,
    },
    /// Where its files are, and how large the picture is that somebody has made of it.
    Files {
        root: PathBuf,
        id: String,
    },
    /// Deletes captures. It is fine if some of them are gone already.
    Remove {
        root: PathBuf,
        ids: Vec<String>,
    },
    RemoveAll {
        root: PathBuf,
    },
    /// The captures that `Clean` would delete now. 0 stands for no limit.
    Outdated {
        root: PathBuf,
        days: u32,
        gigabytes: u32,
    },
    /// Deletes what is too old, and then the oldest ones until the others fit. Tells how many went.
    Clean {
        root: PathBuf,
        days: u32,
        gigabytes: u32,
    },
    /// The bytes that all captures take up.
    Size {
        root: PathBuf,
    },
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Files {
    /// The picture as it was captured.
    image: PathBuf,
    /// The finished image in small.
    preview: Option<PathBuf>,
    /// What was drawn on it. Apart from the picture, so nobody should hand on that one by mistake.
    marks: Option<PathBuf>,
    /// Of the picture after it was turned and cropped, in pixels.
    width: u32,
    height: u32,
}

/// Anything else would depend on how the program was started.
fn history(root: &Path) -> Result<History, Problem> {
    if root.is_absolute() { Ok(History::new(root)) } else { Err(Problem::Invalid) }
}

impl Call {
    pub fn answer(self) -> Answer {
        match self {
            Self::Entries { root } => answer(history(&root)?.entries()),
            Self::Entry { root, id } => answer(history(&root)?.entry(&id)),
            Self::Files { root, id } => answer(files(&history(&root)?, &id).ok_or(Problem::Missing)?),
            Self::Remove { root, ids } => answer(history(&root)?.remove(&ids)?),
            Self::RemoveAll { root } => answer(history(&root)?.remove_all()?),
            Self::Outdated { root, days, gigabytes } => answer(history(&root)?.outdated(days, gigabytes)),
            Self::Clean { root, days, gigabytes } => answer(history(&root)?.clean(days, gigabytes)),
            Self::Size { root } => answer(history(&root)?.size()),
        }
    }
}

fn files(history: &History, id: &str) -> Option<Files> {
    let entry = history.entry(id)?;
    let image = history.image(id)?;
    let (width, height) = size(history, &entry);
    let marks = Some(image.with_file_name("marks.json")).filter(|_| entry.has_marks);
    Some(Files { image, preview: history.preview(id), marks, width, height })
}

/// Only somebody who has changed something can have made the picture smaller.
fn size(history: &History, entry: &HistoryEntry) -> (u32, u32) {
    let whole = (entry.width, entry.height);
    if !entry.has_marks {
        return whole;
    }
    let document = history.marks(&entry.id).and_then(|text| MarkDocument::from_json(&text).ok());
    let Some(frame) = document.and_then(|document| document.frame()) else { return whole };
    let most = if frame.turns.is_multiple_of(2) { whole } else { (whole.1, whole.0) };
    let side = |points: f64, most: u32| ((points * entry.scale).round() as u32).clamp(1, most);
    (side(frame.crop.width, most.0), side(frame.crop.height, most.1))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::time::{Duration, SystemTime};

    use screenshot_model::MarkArea;
    use serde_json::{Value, json};

    use super::*;

    const FIRST: &str = "0A1B2C3D-0000-4000-8000-000000000001";
    const SECOND: &str = "0A1B2C3D-0000-4000-8000-000000000002";

    /// A history that vanishes with the test.
    struct Temporary(PathBuf);

    impl Temporary {
        fn new() -> Self {
            static NUMBER: AtomicU32 = AtomicU32::new(0);
            let number = NUMBER.fetch_add(1, Ordering::Relaxed);
            Self(std::env::temp_dir().join(format!("screenshot-bridge-{}-{number}", std::process::id())))
        }

        /// Keeps a capture of 400 by 200 pixels that was taken so many days ago.
        fn add(&self, id: &str, days: u64, marks: Option<&str>) {
            let entry = HistoryEntry {
                id: id.into(),
                date: SystemTime::now() - Duration::from_secs(days * 24 * 60 * 60),
                kind: "window".into(),
                app_name: Some("Mail".into()),
                apps: None,
                width: 400,
                height: 200,
                scale: 2.0,
                is_shaped: false,
                style: "plain".into(),
                has_marks: false,
                text: None,
                is_temporary: false,
            };
            History::new(&self.0).add(&entry, b"pixels", marks, Some(b"\xFF\xD8\xFF")).unwrap();
        }

        /// Asks the way C# does, with the folder filled in.
        fn ask(&self, mut call: Value) -> Value {
            call["root"] = json!(self.0);
            let reply = crate::answer(json!({ "history": call }).to_string().as_bytes());
            serde_json::from_slice(&reply).unwrap()
        }
    }

    impl Drop for Temporary {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn tells_about_the_captures() {
        let history = Temporary::new();
        assert_eq!(history.ask(json!({ "call": "entries" })), json!({ "answer": [] }));
        history.add(FIRST, 2, None);
        history.add(SECOND, 1, None);
        let entries = history.ask(json!({ "call": "entries" }));
        assert_eq!((&entries["answer"][0]["id"], &entries["answer"][1]["id"]), (&json!(SECOND), &json!(FIRST)));
        let entry = history.ask(json!({ "call": "entry", "id": FIRST }));
        assert_eq!(entry["answer"], entries["answer"][1]);
        assert_eq!((&entry["answer"]["appName"], &entry["answer"]["hasMarks"]), (&json!("Mail"), &json!(false)));
        assert!(history.ask(json!({ "call": "size" }))["answer"].as_u64().unwrap() > 12);
        assert_eq!(history.ask(json!({ "call": "entry", "id": "../.." })), json!({ "answer": null }));
    }

    #[test]
    fn says_where_the_files_are() {
        let history = Temporary::new();
        history.add(FIRST, 0, None);
        let files = &history.ask(json!({ "call": "files", "id": FIRST }))["answer"];
        let path = |name: &str| json!(history.0.join(FIRST).join(name));
        assert_eq!((&files["image"], &files["preview"]), (&path("image.png"), &path("preview.jpg")));
        assert_eq!((&files["marks"], &files["width"], &files["height"]), (&Value::Null, &json!(400), &json!(200)));

        let mut document = MarkDocument::for_picture(200.0, 100.0);
        document.rotate();
        document.crop(MarkArea { x: 10.0, y: 20.0, width: 50.0, height: 120.0 });
        history.add(SECOND, 0, Some(&document.to_json()));
        let files = &history.ask(json!({ "call": "files", "id": SECOND }))["answer"];
        assert_eq!((&files["width"], &files["height"]), (&json!(100), &json!(240)));
        assert_eq!(files["marks"], json!(history.0.join(SECOND).join("marks.json")));
        let missing = "0A1B2C3D-0000-4000-8000-000000000009";
        assert_eq!(history.ask(json!({ "call": "files", "id": missing })), json!({ "problem": "missing" }));
    }

    #[test]
    fn deletes_what_somebody_wants_to_be_deleted() {
        let history = Temporary::new();
        history.add(FIRST, 40, None);
        history.add(SECOND, 0, None);
        let limits = json!({ "call": "outdated", "days": 30, "gigabytes": 0 });
        assert_eq!(history.ask(limits), json!({ "answer": [FIRST] }));
        let limits = json!({ "call": "clean", "days": 30, "gigabytes": 0 });
        assert_eq!(history.ask(limits), json!({ "answer": 1 }));
        assert_eq!(history.ask(json!({ "call": "remove", "ids": [SECOND] })), json!({ "answer": null }));
        assert_eq!(history.ask(json!({ "call": "entries" })), json!({ "answer": [] }));
        assert_eq!(history.ask(json!({ "call": "remove", "ids": ["C:\\"] })), json!({ "problem": "invalid" }));
        history.add(FIRST, 0, None);
        assert_eq!(history.ask(json!({ "call": "remove-all" })), json!({ "answer": null }));
        assert!(!history.0.join(FIRST).exists());
    }

    #[test]
    fn the_folder_needs_a_complete_path() {
        let question = json!({ "history": { "call": "remove-all", "root": "History" } });
        let reply: Value = serde_json::from_slice(&crate::answer(question.to_string().as_bytes())).unwrap();
        assert_eq!(reply, json!({ "problem": "invalid" }));
    }
}
