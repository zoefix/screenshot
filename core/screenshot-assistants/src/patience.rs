use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use crate::process::reach;
use crate::{Assistant, Effort, Kind, Stop, Trouble};

/// How often a waiting thread looks up.
pub(crate) const TICK: Duration = Duration::from_millis(40);
/// The longest that anybody needs from the start to the first question, with all that has to be asked and set by then.
pub(crate) const READY: Duration = Duration::from_secs(360);

#[derive(Clone, Copy)]
struct Limits {
    /// Silence after which it is worth finding out whether there is a connection at all.
    doubt: Duration,
    /// Silence after which there is nothing left to wait for.
    quiet: Duration,
    /// After the assistant itself has reported that the connection is gone.
    lost: Duration,
    whole: Duration,
    /// For the assistant to stop once it was asked to.
    stopping: Duration,
}

const TURN: Limits = Limits {
    doubt: Duration::from_secs(6),
    quiet: Duration::from_secs(45),
    lost: Duration::from_secs(6),
    whole: Duration::from_secs(180),
    stopping: Duration::from_millis(1500),
};

/// Who thinks harder is silent for longer, and not every assistant gives a sign meanwhile.
fn thinking(effort: Option<Effort>) -> Limits {
    let (quiet, whole) = match effort {
        Some(Effort::Off | Effort::Minimal | Effort::Low | Effort::Medium) => return TURN,
        // Nobody knows how hard it thinks by itself.
        None | Some(Effort::High) => (90, 420),
        Some(Effort::Xhigh) => (180, 600),
        Some(Effort::Max | Effort::Ultra) => (300, 900),
    };
    Limits { quiet: Duration::from_secs(quiet), whole: Duration::from_secs(whole), ..TURN }
}

/// How long a whole answer may take.
pub(crate) fn longest(effort: Option<Effort>) -> Duration {
    thinking(effort).whole
}

/// Watches one turn and decides when waiting any longer makes no sense.
pub(crate) struct Patience {
    limits: Limits,
    host: &'static str,
    began: Instant,
    sign: Instant,
    lost: Option<Instant>,
    stopping: Option<Instant>,
    looking: Option<Receiver<bool>>,
}

pub(crate) enum Wait {
    On,
    /// Nobody wants the answer any more, and the assistant does not know yet.
    AskToStop,
    /// It was asked to stop and does not listen.
    GiveUp,
    Over(Trouble),
}

impl Patience {
    pub fn new(assistant: Assistant, effort: Option<Effort>) -> Self {
        Self::with(thinking(effort), assistant.host())
    }

    /// Its model is not at the usual address, so whether that can be reached says nothing.
    pub fn elsewhere(mut self) -> Self {
        self.limits.doubt = self.limits.whole;
        self
    }

    /// It hands over an answer only once that is complete, so silence says nothing either.
    pub fn in_one_piece(mut self) -> Self {
        self.limits.quiet = self.limits.whole;
        self
    }

    /// How long silence is put up with.
    #[cfg(test)]
    pub fn silence(&self) -> Duration {
        self.limits.quiet
    }

    fn with(limits: Limits, host: &'static str) -> Self {
        let now = Instant::now();
        Self { limits, host, began: now, sign: now, lost: None, stopping: None, looking: None }
    }

    /// The assistant is doing something.
    pub fn sign(&mut self) {
        self.sign = Instant::now();
    }

    /// Something of the answer arrives, so there is a connection.
    pub fn heard(&mut self) {
        self.sign();
        self.lost = None;
    }

    pub fn lost(&mut self) {
        self.sign();
        self.lost.get_or_insert_with(Instant::now);
    }

    pub fn is_stopping(&self) -> bool {
        self.stopping.is_some()
    }

    pub fn check(&mut self, stop: &Stop) -> Wait {
        if let Some(since) = self.stopping {
            return if since.elapsed() > self.limits.stopping { Wait::GiveUp } else { Wait::On };
        }
        if stop.asked() {
            self.stopping = Some(Instant::now());
            return Wait::AskToStop;
        }
        if self.lost.is_some_and(|lost| lost.elapsed() > self.limits.lost) {
            return Wait::Over(Trouble::new(Kind::Offline, "lost"));
        }
        let silence = self.sign.elapsed();
        if silence > self.limits.quiet || self.began.elapsed() > self.limits.whole {
            return Wait::Over(Trouble::new(Kind::Slow, "quiet"));
        }
        if silence > self.limits.doubt {
            let looking = self.looking.get_or_insert_with(|| reach(self.host));
            if looking.try_recv() == Ok(false) {
                return Wait::Over(Trouble::new(Kind::Offline, "unreachable"));
            }
        } else {
            self.looking = None;
        }
        Wait::On
    }
}

#[cfg(test)]
mod tests {
    use std::thread::sleep;

    use super::*;
    use crate::process::within;

    const MS: Duration = Duration::from_millis(1);
    const SECOND: Duration = Duration::from_secs(1);
    const SOON: Limits = Limits {
        doubt: Duration::from_secs(900),
        quiet: Duration::from_secs(60),
        lost: Duration::from_secs(30),
        whole: Duration::from_secs(200),
        stopping: Duration::from_secs(30),
    };

    /// So much time goes by, without anybody having to wait for it.
    fn later(patience: &mut Patience, by: Duration) {
        let back = |time: Instant| time - by;
        patience.began = back(patience.began);
        patience.sign = back(patience.sign);
        patience.lost = patience.lost.map(back);
        patience.stopping = patience.stopping.map(back);
    }

    fn over(patience: &mut Patience) -> Option<Kind> {
        match patience.check(&Stop::never()) {
            Wait::Over(trouble) => Some(trouble.kind),
            _ => None,
        }
    }

    #[test]
    fn who_thinks_harder_is_given_longer() {
        let all = Effort::ALL.map(|effort| thinking(Some(effort)));
        assert!(all.is_sorted_by_key(|limits| (limits.quiet, limits.whole)));
        assert!(all.iter().all(|limits| limits.quiet < limits.whole && limits.doubt == TURN.doubt));
        assert!(thinking(None).quiet > TURN.quiet, "nobody knows how hard it thinks");
    }

    #[test]
    fn silence_ends_it_and_signs_keep_it_going() {
        let mut patience = Patience::with(SOON, "nowhere.invalid");
        for _ in 0..3 {
            later(&mut patience, 40 * SECOND);
            assert_eq!(over(&mut patience), None);
            patience.sign();
        }
        later(&mut patience, 70 * SECOND);
        assert_eq!(over(&mut patience), Some(Kind::Slow));
    }

    #[test]
    fn who_answers_in_one_piece_may_be_silent_until_then() {
        let mut patience = Patience::with(SOON, "nowhere.invalid").in_one_piece();
        later(&mut patience, 190 * SECOND);
        assert_eq!(over(&mut patience), None);
        later(&mut patience, 20 * SECOND);
        assert_eq!(over(&mut patience), Some(Kind::Slow));
    }

    #[test]
    fn not_for_ever_even_with_signs() {
        let mut patience = Patience::with(SOON, "nowhere.invalid");
        later(&mut patience, 210 * SECOND);
        patience.sign();
        assert_eq!(over(&mut patience), Some(Kind::Slow));
    }

    #[test]
    fn a_lost_connection_may_come_back() {
        let mut patience = Patience::with(SOON, "nowhere.invalid");
        patience.lost();
        later(&mut patience, 20 * SECOND);
        patience.heard();
        later(&mut patience, 20 * SECOND);
        assert_eq!(over(&mut patience), None);
        patience.lost();
        later(&mut patience, 40 * SECOND);
        patience.lost();
        assert_eq!(over(&mut patience), Some(Kind::Offline), "reported again and again, but lost since the first time");
    }

    #[test]
    fn silence_without_a_connection_is_noticed_early() {
        let limits = Limits { doubt: 10 * MS, quiet: Duration::from_secs(20), ..TURN };
        let mut patience = Patience::with(limits, "nowhere.invalid");
        let began = Instant::now();
        loop {
            sleep(20 * MS);
            match over(&mut patience) {
                Some(kind) => break assert_eq!(kind, Kind::Offline),
                None => assert!(began.elapsed() < Duration::from_secs(8)),
            }
        }
    }

    #[test]
    fn silence_with_a_connection_is_not_a_missing_one() {
        let door = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let there = move || std::net::TcpStream::connect(door.local_addr().unwrap()).is_ok();
        let limits = Limits { doubt: Duration::ZERO, quiet: 300 * MS, ..TURN };
        let mut patience = Patience::with(limits, "nowhere.invalid");
        patience.looking = Some(within(100 * MS, there));
        let kind = loop {
            sleep(10 * MS);
            if let Some(kind) = over(&mut patience) {
                break kind;
            }
        };
        assert_eq!(kind, Kind::Slow);
    }

    #[test]
    fn asked_once_then_given_up() {
        let mut patience = Patience::with(SOON, "nowhere.invalid");
        let stop = Stop::when(|| true);
        assert!(matches!(patience.check(&stop), Wait::AskToStop));
        assert!(matches!(patience.check(&stop), Wait::On));
        later(&mut patience, 40 * SECOND);
        assert!(matches!(patience.check(&stop), Wait::GiveUp));
    }
}
