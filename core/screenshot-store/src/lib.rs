//! What the apps keep on disk: the names of saved images, and the captures of the history.

mod file_name;
mod history;

pub use file_name::{FileNameContext, render_file_name};
pub use history::{History, HistoryEntry, HistoryError};
