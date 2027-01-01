//! Shows which keys are pressed while something is recorded. Nothing of it is kept, written down or reported, and
//! nothing that goes into a password field is ever shown.

mod discretion;
#[cfg(windows)]
mod fields;
mod hands;
mod line;
#[cfg(windows)]
mod listener;
#[cfg(windows)]
mod panel;
mod row;
mod stroke;
#[cfg(windows)]
mod typist;

#[cfg(windows)]
pub use self::fields::{Answer, serve};
#[cfg(windows)]
pub use self::listener::{Heard, Listener};
#[cfg(windows)]
pub use self::panel::Panel;
#[cfg(windows)]
pub use self::typist::{News, Typist};
