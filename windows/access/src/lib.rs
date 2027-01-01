//! Tells screen readers and other aids what is in the windows that Screenshot draws itself.
//!
//! A window hands over a `Scene`, which is a list of everything in it, whenever something has changed. Nothing of this costs anything
//! as long as nobody asks: the library of the system that answers is loaded only then, and until then nobody has to make a scene.

mod scene;
#[cfg(windows)]
mod system;

pub use self::scene::{Change, Item, Place, Role, Scene, changes};
#[cfg(windows)]
pub use self::system::{Deed, Speaker, WANTED, hear, is_wanted, prepare};
