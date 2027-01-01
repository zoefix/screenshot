//! Drawing on the live screen, before and while it is recorded. The marks are in a window that is part of the picture,
//! and the tools are not.

#[cfg(windows)]
mod access;
#[cfg(windows)]
mod board;
mod farewells;
#[cfg(windows)]
mod ink;
mod sketch;
mod tools;

#[cfg(windows)]
pub use self::board::Board;
#[cfg(windows)]
pub use self::sketch::Wish;
pub use self::tools::{COLORS, TOOLS};
#[cfg(windows)]
pub use self::tools::{Choice, digit};
