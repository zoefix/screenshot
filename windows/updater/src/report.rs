//! What the program that stays open gets to know: one line of JSON for each state of the update.

use std::io::Write;
use std::time::{Duration, Instant};

use screenshot_settings::{News, UpdateState, write_message};

use crate::problem::{Problem, Trouble};

/// As often as anybody can see a bar move.
const INTERVAL: Duration = Duration::from_millis(100);

#[derive(Debug)]
pub struct Report<W> {
    out: W,
    last: Option<Instant>,
}

impl<W: Write> Report<W> {
    pub fn new(out: W) -> Self {
        Self { out, last: None }
    }

    /// Fails when nobody listens any more. Then the app was closed, and there is no reason to go on.
    pub fn say(&mut self, state: &UpdateState) -> Result<(), Trouble> {
        write_message(&mut self.out, state).map_err(|_| Trouble::new(Problem::Unknown, "nobody listens"))
    }

    /// Leaves out what comes too soon after the last one, but never the end.
    pub fn progress(&mut self, news: &News, share: f64) -> Result<(), Trouble> {
        if self.is_due(Instant::now(), share) {
            return self.say(&UpdateState::Loading { news: news.clone(), share });
        }
        Ok(())
    }

    fn is_due(&mut self, now: Instant, share: f64) -> bool {
        let is_due = share >= 1.0 || self.last.is_none_or(|last| now.duration_since(last) >= INTERVAL);
        if is_due {
            self.last = Some(now);
        }
        is_due
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use screenshot_settings::read_message;

    use super::*;

    #[test]
    fn speaks_ten_times_a_second_at_most() {
        let mut report = Report::new(Vec::new());
        let start = Instant::now();
        let mut said = Vec::new();
        for step in 0..=100 {
            let now = start + Duration::from_millis(step * 7);
            if report.is_due(now, step as f64 / 100.0) {
                said.push(step);
            }
        }
        assert_eq!(said, [0, 15, 30, 45, 60, 75, 90, 100]);
    }

    #[test]
    fn writes_one_state_on_each_line() {
        let news = News { version: "1.2.0".into(), notes: "- One\n- Two".into(), ..News::default() };
        let mut report = Report::new(Vec::new());
        report.progress(&news, 0.0).unwrap();
        report.progress(&news, 1.0).unwrap();
        report.say(&UpdateState::Installing { news: news.clone() }).unwrap();

        let mut lines = report.out.as_slice();
        let mut states = Vec::new();
        while let Some(state) = read_message::<UpdateState>(&mut lines).unwrap() {
            states.push(state);
        }
        let loading = |share| UpdateState::Loading { news: news.clone(), share };
        assert_eq!(states, [loading(0.0), loading(1.0), UpdateState::Installing { news: news.clone() }]);
    }

    #[test]
    fn notices_that_nobody_listens() {
        struct Closed;
        impl Write for Closed {
            fn write(&mut self, _: &[u8]) -> io::Result<usize> {
                Err(io::ErrorKind::BrokenPipe.into())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        assert!(Report::new(Closed).say(&UpdateState::Current).is_err());
    }
}
