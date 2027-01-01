//! One capture that somebody draws on, crops and turns in a window of its own.

mod area;
#[cfg(windows)]
mod canvas;
mod crop;
#[cfg(windows)]
mod editing;
#[cfg(windows)]
mod finish;
mod layout;
mod session;
mod state;
#[cfg(windows)]
mod stored;
mod turn;

pub use area::{Handle, Keys};
#[cfg(windows)]
pub use canvas::{Canvas, Scene};
pub use crop::{Crop, Ratio};
#[cfg(windows)]
pub use editing::Editing;
#[cfg(windows)]
pub use finish::finished;
pub use layout::{Around, Layout, Spot};
pub use session::{Pointer, Session};
pub use state::{Request, State};
#[cfg(windows)]
pub use stored::{Saver, open};
pub use turn::{cut, turned};
