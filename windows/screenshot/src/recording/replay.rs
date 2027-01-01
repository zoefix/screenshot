//! Keeping the last seconds of a screen for as long as the user wants it, whatever happens to the computer meanwhile:
//! of which screen, and what follows when it fails.

use screenshot_recording::Problem;

use super::plan::Target;

/// How long to wait after a failure, in seconds. The last one counts for all that follow.
const PAUSES: [u32; 4] = [2, 5, 15, 60];
/// After so many seconds a failure has nothing to do with the one before.
const CALM: f64 = 60.0;

/// How often it has failed in a row.
#[derive(Debug, Default)]
pub struct Patience {
    failures: usize,
}

impl Patience {
    /// After how many seconds to try again. `lasted` is how long it has worked before, if it has.
    pub fn wait(&mut self, lasted: Option<f64>) -> u32 {
        if lasted.is_some_and(|seconds| seconds > CALM) {
            self.failures = 0;
        }
        let pause = PAUSES[self.failures.min(PAUSES.len() - 1)];
        self.failures += 1;
        pause
    }
}

/// Whether it makes sense to try again. Otherwise the user has to do something about it first.
pub fn is_passing(problem: &Problem) -> bool {
    match problem {
        Problem::DiskFull | Problem::NoMedia | Problem::NoCapture => false,
        Problem::NoEncoder | Problem::SourceGone | Problem::Nothing | Problem::Other { .. } => true,
    }
}

/// The screen with this name. As long as it is not connected, the first one takes its place.
pub fn chosen(screens: Vec<Target>, name: &str) -> Option<Target> {
    let index = screens.iter().position(|screen| screen.display == name).unwrap_or(0);
    screens.into_iter().nth(index)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::Area;

    #[test]
    fn waits_longer_every_time() {
        let mut patience = Patience::default();
        let waits: Vec<u32> = (0..6).map(|_| patience.wait(None)).collect();
        assert_eq!(waits, [2, 5, 15, 60, 60, 60]);
        assert_eq!(patience.wait(Some(59.0)), 60);
        assert_eq!(patience.wait(Some(61.0)), 2, "it has worked for a while");
        assert_eq!(patience.wait(Some(1.0)), 5);
    }

    #[test]
    fn some_problems_do_not_go_away_by_themselves() {
        assert!(is_passing(&Problem::SourceGone) && is_passing(&Problem::Other { detail: String::new() }));
        assert!(!is_passing(&Problem::DiskFull) && !is_passing(&Problem::NoMedia));
    }

    #[test]
    fn stays_with_the_screen_of_the_user() {
        let screen =
            |name: &str| Target::whole(name.to_owned(), Area { right: 1920, bottom: 1080, ..Area::default() }, 1.0);
        let name = |screens: Vec<Target>| chosen(screens, "second").map(|screen| screen.display);
        assert_eq!(name(vec![screen("first"), screen("second")]).as_deref(), Some("second"));
        assert_eq!(name(vec![screen("first")]).as_deref(), Some("first"));
        assert_eq!(name(Vec::new()), None);
    }
}
