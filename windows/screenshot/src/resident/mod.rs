//! What is there while nothing is captured: an icon in the notification area and the hot keys.

pub mod autostart;
pub mod hot_keys;
pub mod instance;
mod menu;
mod print_screen;
mod system;
mod touch;
mod tray;

pub use hot_keys::HotKeys;
pub use menu::{Filming, Menu};
pub use print_screen::{give_back as give_back_print_screen, read as print_screen_setting};
pub use system::{accent, country, is_calm, is_listening, limit_libraries, use_dark_menus, wanted_contrast};
pub use touch::Touch;
pub use tray::{Look, Tray};
