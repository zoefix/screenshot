//! Keeps captures on this computer, so that they can be found, copied and changed later.

use std::path::PathBuf;

/// Nothing of the captures stays in memory. Any thread may have one.
#[derive(Debug, Clone)]
pub struct Keeper {
    folder: PathBuf,
}

impl Keeper {
    pub fn new(folder: PathBuf) -> Self {
        Self { folder }
    }
}
