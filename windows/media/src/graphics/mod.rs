//! Pictures on the graphics card, and how they get into a form that encoders take.

mod adapters;
mod converter;
mod device;
mod frames;
mod processor;

pub use adapters::{Adapter, has_card};
pub use converter::{Converter, Route, copy_part};
pub use device::{Graphics, Locked, about};
pub use frames::{Frames, Picture};
pub use processor::{Colors, Processor};
