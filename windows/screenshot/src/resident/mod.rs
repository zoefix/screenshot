//! What is there while nothing is captured: an icon in the notification area and the hot keys.

pub mod autostart;
pub mod hot_keys;
pub mod instance;
mod print_screen;
mod system;
mod tray;

pub use hot_keys::HotKeys;
pub use print_screen::{give_back as give_back_print_screen, read as print_screen_setting};
pub use system::{accent, is_calm, limit_libraries, use_dark_menus};
pub use tray::{Filming, Look, Menu, Tray};
