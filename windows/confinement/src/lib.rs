//! Takes away from a program what it does not need, before it looks at anything that comes from elsewhere. Decoders have
//! mistakes, and a picture may be made for one of them. Whatever it does to this process then, files of the user do not
//! change, and no other program starts.

#[cfg(windows)]
mod system;

use std::io;

/// Holds for the rest of the life of this process. It can go on reading files, and writing to those that are open.
#[cfg(windows)]
pub fn confine() -> io::Result<()> {
    system::stay_alone()?;
    system::lower()?;
    system::refuse_libraries();
    Ok(())
}

/// The programs only run on Windows, and are tested in other places.
#[cfg(not(windows))]
pub fn confine() -> io::Result<()> {
    Ok(())
}
