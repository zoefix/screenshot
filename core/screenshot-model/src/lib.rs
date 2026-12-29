//! The marks people draw on an image: their geometry, how they change, and what to paint.

mod area;
mod arrow;
mod content;
mod document;
mod drawing;
mod frame;
mod geometry;
mod history;
mod label;
mod lens;
mod mark;
mod path;
mod picture;
mod saved;
mod selection;
mod stroke;
mod style;

pub use document::MarkDocument;
pub use frame::MarkFrame;
pub use geometry::{MarkArea, MarkPoint};
pub use picture::{MarkCommand, MarkLevel, MarkPath, MarkPicture, MarkStep, MarkVeil};
pub use saved::MarkError;
pub use selection::{MarkDirection, MarkHandle, MarkHit, MarkModifiers, MarkPart, MarkSelection};
pub use style::{MarkAlignment, MarkFill, MarkLine, MarkRedaction, MarkStyle, MarkTool, mark_style};
