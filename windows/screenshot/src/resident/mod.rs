//! What is there while nothing is captured: an icon in the notification area and the hot key.

mod system;
mod tray;

pub use system::{accent, is_calm, is_second, limit_libraries};
pub use tray::{Choice, Tray};
