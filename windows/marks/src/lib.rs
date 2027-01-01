//! Turns what people do with the pointer and the keyboard into marks on a picture. Knows nothing about windows, so the
//! selection and the editor work the same way.

mod controller;
mod keyboard;
mod listed;
mod options;
mod styles;
mod tools;
mod typing;

pub use controller::{Controller, Cursor, Effect, Hint, Measure};
pub use keyboard::Command;
pub use options::{COLORS, Choice, MarkOption, Name, Shown, options};
pub use styles::Styles;
pub use tools::{EXTRA, TOOLBAR, digit, key, tool_for};
pub use typing::{Step, Typing};
