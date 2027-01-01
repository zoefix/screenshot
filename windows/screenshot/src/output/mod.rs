//! Where pixels go and where they come from: the clipboard, and files for those that nobody looks at right now.

mod clipboard;
mod found;
mod shelf;

pub use clipboard::{Parcel, copy_text};
pub use found::copied_picture;
pub use shelf::{Original, new_folder, read_shot, write_shot};
