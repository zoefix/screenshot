//! When each mark goes away, if the user wants them to do that by themselves. Times are in seconds.

/// How long a mark stays after the hand has let go of it.
const PATIENCE: f64 = 3.0;

#[derive(Debug, Default)]
pub struct Farewells {
    times: Vec<(u64, f64)>,
}

impl Farewells {
    /// `marks` are all that there are. Each new one gets a time of its own, and the others keep theirs.
    pub fn plan(&mut self, marks: &[u64], now: f64) {
        self.times.retain(|(id, _)| marks.contains(id));
        let is_new = |id: &u64| !self.times.iter().any(|(known, _)| known == id);
        let new: Vec<(u64, f64)> = marks.iter().copied().filter(is_new).map(|id| (id, now + PATIENCE)).collect();
        self.times.extend(new);
    }

    /// From now on all of them stay.
    pub fn forget(&mut self) {
        self.times.clear();
    }

    /// The marks whose time has come. The one that somebody still works with waits.
    pub fn take_due(&mut self, now: f64, held: Option<u64>) -> Vec<u64> {
        let is_due = |(id, time): &mut (u64, f64)| *time <= now && held != Some(*id);
        self.times.extract_if(.., is_due).map(|(id, _)| id).collect()
    }

    /// Whether anybody has to look at the clock.
    pub fn is_empty(&self) -> bool {
        self.times.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_mark_has_its_own_time() {
        let mut farewells = Farewells::default();
        farewells.plan(&[1], 10.0);
        farewells.plan(&[1, 2], 12.0);
        assert!(farewells.take_due(12.9, None).is_empty());
        assert_eq!(farewells.take_due(13.0, None), [1]);
        // It is gone from the picture as well, and the other one keeps its time.
        farewells.plan(&[2], 13.0);
        assert_eq!(farewells.take_due(15.0, None), [2]);
        assert!(farewells.is_empty());
    }

    #[test]
    fn what_somebody_works_with_stays() {
        let mut farewells = Farewells::default();
        farewells.plan(&[1, 2], 0.0);
        assert_eq!(farewells.take_due(5.0, Some(2)), [1]);
        assert_eq!(farewells.take_due(5.1, None), [2]);
    }

    #[test]
    fn nobody_waits_for_what_was_taken_back() {
        let mut farewells = Farewells::default();
        farewells.plan(&[1, 2], 0.0);
        farewells.plan(&[2], 1.0);
        assert_eq!(farewells.take_due(3.0, None), [2]);
        farewells.plan(&[3], 4.0);
        farewells.forget();
        assert!(farewells.is_empty() && farewells.take_due(99.0, None).is_empty());
    }
}
