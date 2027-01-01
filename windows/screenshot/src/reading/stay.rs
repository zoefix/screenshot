//! How long the card stays when nobody needs it.

/// Times are in milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stay {
    most: u32,
    /// None for as long as nobody closes it.
    left: Option<u32>,
}

impl Stay {
    pub fn new(seconds: u32) -> Self {
        let most = seconds.saturating_mul(1000);
        Self { most, left: Some(most) }
    }

    /// Somebody works with it, and will close it when they are done.
    pub fn keep(&mut self) {
        self.left = None;
    }

    /// So much time has gone by. Whoever looks at it gets all of the time again afterwards. Returns whether it has to
    /// go.
    pub fn pass(&mut self, time: u32, is_needed: bool) -> bool {
        let Some(left) = &mut self.left else { return false };
        *left = if is_needed { self.most } else { left.saturating_sub(time) };
        *left == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn goes_when_nobody_needs_it() {
        let mut stay = Stay::new(1);
        assert!(!stay.pass(600, false));
        // Somebody looks at it, and after that it has all of its time again.
        assert!(!stay.pass(600, true) && !stay.pass(600, false));
        assert!(stay.pass(600, false));
    }

    #[test]
    fn stays_with_whoever_works_with_it() {
        let mut stay = Stay::new(1);
        stay.keep();
        assert!((0..100).all(|_| !stay.pass(1000, false)));
    }
}
