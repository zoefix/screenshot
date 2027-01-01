//! What this program and `screenshot-reader.exe` have in common: how they talk, what the second one does, and how to
//! have it done.

mod clerk;
mod client;
pub(crate) mod limits;
mod message;
mod office;
mod picture;
mod program;
mod service;
#[cfg(test)]
mod tests;

pub use self::client::{Client, Ticket};
pub use self::limits::length as picture_length;
pub use self::message::Urgency;
pub use self::picture::Picture;
pub use self::service::{Engine, Waiting, serve};
