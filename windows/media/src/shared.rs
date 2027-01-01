//! Objects of the system on more than one thread.

use std::ops::Deref;

/// Something that every thread may use. The compiler cannot know that this is true for the objects of Media Foundation.
/// All threads here belong to the multithreaded apartment, so nothing has to be marshaled.
#[derive(Debug, Clone)]
pub struct Shared<T>(T);

// SAFETY: See above. Whoever wraps something in it makes sure of that.
unsafe impl<T> Send for Shared<T> {}
// SAFETY: As above.
unsafe impl<T> Sync for Shared<T> {}

impl<T> Shared<T> {
    pub fn new(object: T) -> Self {
        Self(object)
    }
}

impl<T> Deref for Shared<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.0
    }
}
