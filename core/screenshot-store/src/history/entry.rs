use std::fmt;
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use super::time;

/// More than anybody writes into one image. Whoever searches has all texts in memory.
const MAX_TEXT: usize = 64 * 1024;

/// Longer than any image.
const MAX_SIDE: u32 = 1_000_000;

/// More apps than anybody sees at once.
const MAX_APPS: usize = 64;

/// A capture, as `entry.json` describes it. What its kind and its style are called is the business of the apps, so an
/// older app can still clean up what a newer one has left.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub id: String,
    #[serde(with = "time")]
    pub date: SystemTime,
    pub kind: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub app_name: Option<String>,
    /// The identifiers of all apps that can be seen, so that the user can keep some of them away from others. Nothing for
    /// captures of versions that did not write it down.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub apps: Option<Vec<String>>,
    /// Pixels.
    pub width: u32,
    pub height: u32,
    /// Pixels per point.
    pub scale: f64,
    /// The image has the transparent corners of its window already.
    #[serde(default)]
    pub is_shaped: bool,
    pub style: String,
    #[serde(default)]
    pub has_marks: bool,
    /// What is written in the image, if the user wants to search for it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    /// Only here while somebody works with it: the user does not want a history.
    #[serde(default)]
    pub is_temporary: bool,
}

impl HistoryEntry {
    /// The entry for the capture with this identifier, or nothing if its numbers make no sense.
    pub(super) fn checked(mut self, id: &str) -> Option<Self> {
        let sides = 1..=MAX_SIDE;
        if !sides.contains(&self.width) || !sides.contains(&self.height) || !(0.1..=100.0).contains(&self.scale) {
            return None;
        }
        if let Some(text) = &mut self.text {
            text.truncate(text.floor_char_boundary(MAX_TEXT));
        }
        if let Some(apps) = &mut self.apps {
            apps.truncate(MAX_APPS);
        }
        id.clone_into(&mut self.id);
        Some(self)
    }
}

impl fmt::Debug for HistoryEntry {
    /// Without the apps and the text: what people look at does not belong in a log.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { id, date, kind, .. } = self;
        let mut entry = formatter.debug_struct("HistoryEntry");
        entry.field("id", id).field("date", date).field("kind", kind).finish_non_exhaustive()
    }
}
