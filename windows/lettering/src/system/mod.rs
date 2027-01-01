//! The fonts of this system.

#[cfg(windows)]
mod direct_write;
#[cfg(not(windows))]
mod nothing;
#[cfg(windows)]
mod signs;

#[cfg(windows)]
pub use self::direct_write::SystemFonts;
#[cfg(not(windows))]
pub use self::nothing::SystemFonts;
