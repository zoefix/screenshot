//! The settings of the app, and what its programs tell each other about them.
//!
//! The program that stays open is the only one that writes the file. The one with the windows gets all values over a pipe
//! and asks for changes the same way. Names and values are those of the app for macOS.

mod choices;
mod hot_key;
mod keys;
mod messages;
mod secret;
mod store;

pub use choices::{
    BackdropChoice, CameraCorner, CameraShape, ColorFormat, ImageFormat, ImageScale, Language, OutputRatio,
    OutputStyle, RecordFormat, ShadowChoice, ShownKeys, ThumbnailSide, TranslationEngine, TranslationView,
};
pub use hot_key::{HotKey, Modifiers};
pub use keys::{AnyKey, Key, SERVICES, all_keys, key};
pub use messages::{
    CaptureAction, FromStudio, KeyAction, News, Pane, StudioWindow, ToStudio, UpdateState, read_message, write_message,
};
pub use secret::{wipe, wipe_bytes};
pub use store::{Refused, Settings};
