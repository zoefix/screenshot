//! Where words begin and end, for whoever clicks twice.

mod rules;
#[cfg(windows)]
mod system;

use std::ops::Range;

pub use self::rules::Rules;
#[cfg(windows)]
pub use self::system::SystemWords;

pub trait Words {
    /// The word that has the letter at this place, in bytes of the text. Between two words it is the space.
    fn around(&self, text: &str, at: usize) -> Range<usize>;
}
