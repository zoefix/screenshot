//! What a recording is doing, and what may come next. Whatever is asked for at the wrong moment does nothing.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// The bar offers what can be in the movie. The other program gets everything ready meanwhile.
    Ready,
    /// So many seconds are left.
    Counting(u32),
    /// The other program was asked to begin.
    Starting,
    Running,
    Paused,
    /// Nothing more is recorded, and the movie is on its way.
    Finishing,
}

/// What somebody wants, or what has happened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// The hot key goes on with whatever comes next. `countdown` is in seconds, and may be 0.
    HotKey {
        countdown: u32,
    },
    /// The large button, or Return.
    Begin {
        countdown: u32,
    },
    /// A second has gone by.
    Tick,
    /// Nobody wants to wait for the rest of the seconds.
    Skip,
    /// The cross, or Escape.
    Cancel,
    /// The other program has begun.
    Started,
    /// Or the other way around.
    Pause,
    Restart,
    Discard,
    Stop,
}

/// What has to be done about it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deed {
    /// Shows how many seconds are left.
    Count(u32),
    /// Nothing is counted any more, and the bar offers everything again.
    Offer,
    Start,
    /// The movie has begun, so there is something to control.
    Run,
    Pause {
        is_paused: bool,
    },
    /// Throws away what there is, and begins again.
    Restart,
    Discard,
    Stop,
    /// Takes everything off the screen.
    Close,
}

#[derive(Debug)]
pub struct State {
    phase: Phase,
}

impl State {
    pub fn new() -> Self {
        Self { phase: Phase::Ready }
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// Whether there is a movie that gets longer, or could.
    pub fn is_running(&self) -> bool {
        matches!(self.phase, Phase::Running | Phase::Paused)
    }

    /// Whether anything about the movie can still be chosen.
    pub fn is_open(&self) -> bool {
        matches!(self.phase, Phase::Ready | Phase::Counting(_))
    }

    /// Nothing when it makes no sense at the moment.
    pub fn step(&mut self, event: Event) -> Option<Deed> {
        use Phase::{Counting, Finishing, Paused, Ready, Running, Starting};
        let (phase, deed) = match (self.phase, event) {
            (Ready, Event::HotKey { countdown: 0 } | Event::Begin { countdown: 0 })
            | (Counting(0 | 1), Event::Tick)
            | (Counting(_), Event::Skip) => (Starting, Deed::Start),
            (Ready, Event::HotKey { countdown } | Event::Begin { countdown }) => {
                (Counting(countdown), Deed::Count(countdown))
            }
            (Ready, Event::Cancel) => (Ready, Deed::Close),
            (Counting(seconds), Event::Tick) => (Counting(seconds - 1), Deed::Count(seconds - 1)),
            (Counting(_), Event::HotKey { .. } | Event::Begin { .. } | Event::Cancel) => (Ready, Deed::Offer),
            (Starting, Event::Started) => (Running, Deed::Run),
            (Running, Event::Pause) => (Paused, Deed::Pause { is_paused: true }),
            (Paused, Event::Pause) => (Running, Deed::Pause { is_paused: false }),
            (Running | Paused, Event::HotKey { .. } | Event::Stop) => (Finishing, Deed::Stop),
            (Running | Paused, Event::Restart) => (Starting, Deed::Restart),
            (Running | Paused, Event::Discard) => (Finishing, Deed::Discard),
            _ => return None,
        };
        self.phase = phase;
        Some(deed)
    }

    /// The other program has ended it, or has gone. Returns whether that comes as a surprise.
    pub fn end(&mut self) -> bool {
        std::mem::replace(&mut self.phase, Phase::Finishing) != Phase::Finishing
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Event; 10] = [
        Event::HotKey { countdown: 3 },
        Event::Begin { countdown: 3 },
        Event::Tick,
        Event::Skip,
        Event::Cancel,
        Event::Started,
        Event::Pause,
        Event::Restart,
        Event::Discard,
        Event::Stop,
    ];

    fn at(phase: Phase) -> State {
        State { phase }
    }

    #[test]
    fn goes_from_the_choice_to_the_movie() {
        let mut state = State::new();
        assert_eq!(state.step(Event::Begin { countdown: 2 }), Some(Deed::Count(2)));
        assert!(state.is_open());
        assert_eq!(state.step(Event::Tick), Some(Deed::Count(1)));
        assert_eq!(state.step(Event::Tick), Some(Deed::Start));
        assert!(!state.is_open() && !state.is_running(), "the other program has not said anything yet");
        assert_eq!(state.step(Event::Started), Some(Deed::Run));
        assert_eq!(state.step(Event::Pause), Some(Deed::Pause { is_paused: true }));
        assert!(state.is_running());
        assert_eq!(state.step(Event::Pause), Some(Deed::Pause { is_paused: false }));
        assert_eq!(state.step(Event::Stop), Some(Deed::Stop));
        assert_eq!(state.phase(), Phase::Finishing);
        assert!(!state.end(), "that is what somebody wanted");
    }

    #[test]
    fn begins_at_once_without_a_countdown() {
        let mut state = State::new();
        assert_eq!(state.step(Event::HotKey { countdown: 0 }), Some(Deed::Start));
        assert_eq!(state.phase(), Phase::Starting);
        assert!(state.end(), "nobody has asked for that");
    }

    #[test]
    fn nobody_has_to_wait_for_the_end_of_the_countdown() {
        let mut state = at(Phase::Counting(5));
        assert_eq!((state.step(Event::Skip), state.phase()), (Some(Deed::Start), Phase::Starting));
        assert_eq!(state.step(Event::Tick), None, "the last second has nothing to do any more");
    }

    #[test]
    fn whatever_has_begun_it_stops_the_countdown() {
        for event in [Event::HotKey { countdown: 3 }, Event::Begin { countdown: 3 }, Event::Cancel] {
            let mut state = at(Phase::Counting(2));
            assert_eq!((state.step(event), state.phase()), (Some(Deed::Offer), Phase::Ready));
        }
    }

    #[test]
    fn the_hot_key_goes_on_with_what_comes_next() {
        let key = Event::HotKey { countdown: 3 };
        for (phase, deed) in [
            (Phase::Ready, Some(Deed::Count(3))),
            (Phase::Counting(1), Some(Deed::Offer)),
            (Phase::Starting, None),
            (Phase::Running, Some(Deed::Stop)),
            (Phase::Paused, Some(Deed::Stop)),
            (Phase::Finishing, None),
        ] {
            assert_eq!(at(phase).step(key), deed, "{phase:?}");
        }
    }

    #[test]
    fn what_makes_no_sense_changes_nothing() {
        let sensible = |phase: Phase| -> Vec<Event> {
            use Event::*;
            let (key, begin) = (HotKey { countdown: 3 }, Begin { countdown: 3 });
            match phase {
                Phase::Ready => vec![key, begin, Cancel],
                Phase::Counting(_) => vec![key, begin, Tick, Skip, Cancel],
                Phase::Starting => vec![Started],
                Phase::Running | Phase::Paused => vec![key, Pause, Restart, Discard, Stop],
                Phase::Finishing => vec![],
            }
        };
        for phase in
            [Phase::Ready, Phase::Counting(2), Phase::Starting, Phase::Running, Phase::Paused, Phase::Finishing]
        {
            for event in ALL {
                let mut state = at(phase);
                let has_done_something = state.step(event).is_some();
                assert_eq!(has_done_something, sensible(phase).contains(&event), "{event:?} while {phase:?}");
                assert!(has_done_something || state.phase() == phase);
            }
        }
    }

    #[test]
    fn beginning_again_waits_for_the_other_program() {
        for phase in [Phase::Running, Phase::Paused] {
            let mut state = at(phase);
            assert_eq!(state.step(Event::Restart), Some(Deed::Restart));
            assert_eq!(state.step(Event::Restart), None, "once is enough");
            assert_eq!(state.step(Event::Started), Some(Deed::Run));
        }
    }
}
