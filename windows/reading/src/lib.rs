//! What is written in a picture, and how to ask `screenshot-reader.exe` for it.
//!
//! `Reading` has every line with the place of every letter. Everything else comes from that: the text the way people
//! read it, what should not leave the computer by accident, and a text that can be selected right in the picture.

mod area;
mod letters;
mod lights;
mod links;
mod picture_text;
pub mod reader;
mod reading;
mod secrets;
mod selection;
mod session;
mod stops;
#[cfg(test)]
mod testing;
mod texts;
mod transcript;
mod words;

pub use screenshot_text::{ArrangedBlock, BlockKind, SecretKind};

pub use self::area::Area;
pub use self::letters::is_dense;
pub use self::lights::Light;
pub use self::links::{Link, links, page};
pub use self::picture_text::PictureText;
pub use self::reader::{Client, Picture, Ticket, Urgency, picture_length};
pub use self::reading::{Code, Line, Problem, Reading};
pub use self::secrets::Secret;
pub use self::selection::Selection;
pub use self::session::{Offer, Pointed, Press, Session};
pub use self::stops::{Stop, title};
pub use self::texts::for_clipboard;
#[cfg(windows)]
pub use self::words::SystemWords;
pub use self::words::{Rules, Words};
