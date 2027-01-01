//! What everything on the screen is made of: visuals that the desktop window manager puts together, and the small
//! pictures on them, drawn on the processor.

mod easel;
mod letters;
mod mist;
mod pen;

pub use easel::{Easel, Target, vector};
pub use letters::{Font, Letters, Weight};
pub use mist::{Mist, STEP};
pub use pen::{CORNER, Paint, Pen, Stroke, white};
