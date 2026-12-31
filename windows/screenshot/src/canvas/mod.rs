//! What everything on the screen is made of: visuals that the desktop window manager puts together, and the small
//! pictures on them, drawn on the processor.

mod easel;
mod mist;
mod pen;

pub use easel::{Easel, Target, vector};
pub use mist::{Mist, STEP};
pub use pen::{CORNER, Font, Paint, Pen, Weight, lay_out, white};
