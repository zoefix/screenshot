//! Wakes up the thread on which everything comes together.

use std::sync::{Condvar, Mutex, PoisonError};
use std::time::Duration;

#[derive(Debug, Default)]
pub struct Bell {
    has_rung: Mutex<bool>,
    changed: Condvar,
}

impl Bell {
    /// Something has come. If nobody is waiting, the next one does not have to.
    pub fn ring(&self) {
        *self.has_rung.lock().unwrap_or_else(PoisonError::into_inner) = true;
        self.changed.notify_one();
    }

    /// Waits until somebody rings, but not for longer than this.
    pub fn wait(&self, patience: Duration) {
        let has_rung = self.has_rung.lock().unwrap_or_else(PoisonError::into_inner);
        let waited = self.changed.wait_timeout_while(has_rung, patience, |has_rung| !*has_rung);
        *waited.unwrap_or_else(PoisonError::into_inner).0 = false;
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::thread;
    use std::time::Instant;

    use super::*;

    #[test]
    fn nobody_waits_for_what_has_come_already() {
        let (bell, start) = (Arc::new(Bell::default()), Instant::now());
        bell.ring();
        bell.ring();
        bell.wait(Duration::from_secs(60));
        let other = bell.clone();
        let ringer = thread::spawn(move || other.ring());
        bell.wait(Duration::from_secs(60));
        ringer.join().unwrap();
        assert!(start.elapsed() < Duration::from_secs(30));
        bell.wait(Duration::from_millis(1));
    }
}
