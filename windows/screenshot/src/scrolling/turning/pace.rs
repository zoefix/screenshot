//! Decides how far a page is turned next, going by the pictures that were put together so far: never by more than a
//! third of the area from one of them to the next, more slowly after one was lost, and faster again when it goes well.
//! Knows nothing of windows, messages and clocks: times are seconds since any moment, and lengths are points.

use std::ops::RangeInclusive;

use screenshot_output::{Growth, Progress};

use super::Ending;
use super::gauge::{Gauge, LINE};

/// What a tick of the wheel asks for. It stands for one line in the settings of the user, and most browsers make this
/// of it. Three ticks are a whole notch, as long as nobody has changed the settings.
pub const TICK: f64 = 100.0 / 3.0;
pub const NOTCH: i32 = 3;

/// So much that every page would move. Some programs wait for a whole notch.
const ENOUGH: f64 = TICK * NOTCH as f64;
/// A page that has not moved for this long, although it was asked to, is at its end. Many load what comes next only
/// then.
const STILLNESS: RangeInclusive<f64> = 1.6..=4.0;
/// After this time nothing that was asked for is still on its way.
const PATIENCE: RangeInclusive<f64> = 0.4..=2.0;
/// If nobody looks at a picture for this long, none is waiting either.
const MARGIN: f64 = 0.1;
/// How often it goes back for a picture that fits before it gives up.
const MOST_RETURNS: u32 = 8;
/// Far less than a tick, and more than what gets lost when numbers are rounded.
const NEARLY: f64 = 0.01;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// So many ticks of the wheel toward the end of the page, or back if there are less than none.
    Turn(i32),
    Wait,
    Stop(Ending),
}

#[derive(Debug, Clone)]
pub struct Pace {
    /// Of the area, along the page.
    length: f64,
    /// Points in a second.
    top_speed: f64,
    /// Enough to see something move, even if it moves by whole lines.
    least_room: f64,

    speed: f64,
    /// How far the page may get ahead of the pictures.
    room: f64,
    gauge: Gauge,
    /// The page has gone further than it was asked to. It has to rest, so that somebody can compare.
    is_settling: bool,
    /// The program does nothing with less than a whole notch.
    is_coarse: bool,
    /// How far the page could have been turned by now, but not by a whole tick.
    credit: f64,
    last_step: Option<f64>,
    last_turn: f64,
    /// When the last picture was taken that shows it further down.
    last_move: f64,
    /// How long the program has taken to do what it was asked to, when it was slow. It is forgotten little by little.
    response: f64,

    /// Since when the page has been asked to move without doing so, and how far.
    still_since: Option<f64>,
    pushed: f64,
    has_moved: bool,

    /// Somebody is looking at a picture, and since when. If not, when that has ended.
    is_looking: bool,
    look_start: f64,
    look_end: f64,
    /// Until when the pictures so far show what the page has done.
    seen_until: f64,

    is_lost: bool,
    is_full: bool,
    /// How far it still has to go back, how often it has done so, and how many pixels the image had by then.
    way_back: f64,
    returns: u32,
    length_at_loss: u32,
}

fn clamped(value: f64, range: RangeInclusive<f64>) -> f64 {
    value.clamp(*range.start(), *range.end())
}

impl Pace {
    /// `length` is that of the area along the page, with `scale` pixels in each point. `last` is what is known of the
    /// page already.
    pub fn new(length: f64, scale: f64, last: Option<Progress>) -> Self {
        const NEVER: f64 = f64::NEG_INFINITY;
        let top_speed = (1.5 * length).min(900.0);
        let least_room = (length / 12.0).max(TICK).min((length / 3.0).max(TICK));
        let mut pace = Self {
            length,
            top_speed,
            least_room,
            speed: top_speed / 3.0,
            room: least_room,
            gauge: Gauge::new(scale),
            is_settling: false,
            is_coarse: false,
            credit: 0.0,
            last_step: None,
            last_turn: NEVER,
            last_move: NEVER,
            response: 0.0,
            still_since: None,
            pushed: 0.0,
            // If more than one picture is there and nothing moves any more, this is the end.
            has_moved: last.is_some_and(|last| f64::from(last.length) > length * scale + 1.0),
            is_looking: false,
            look_start: NEVER,
            look_end: NEVER,
            seen_until: NEVER,
            is_lost: false,
            is_full: false,
            way_back: 0.0,
            returns: 0,
            length_at_loss: 0,
        };
        if let Some(last) = last {
            pace.saw(last, NEVER);
        }
        pace
    }

    // MARK: Pictures

    /// Somebody begins to find out where a new picture belongs. It may have been waiting for that, and be as old as the
    /// last look.
    pub fn look(&mut self, now: f64) {
        if now - self.look_end >= MARGIN {
            self.seen_until = now;
        }
        (self.is_looking, self.look_start) = (true, now);
    }

    pub fn saw(&mut self, progress: Progress, now: f64) {
        (self.is_looking, self.look_end, self.seen_until) = (false, now, self.look_start);
        match progress.growth {
            Growth::Full => self.is_full = true,
            Growth::Lost if !self.is_lost => self.lose(progress),
            Growth::Lost => {}
            Growth::Appended | Growth::Unchanged => self.fit(progress),
        }
    }

    fn fit(&mut self, progress: Progress) {
        let is_fresh = self.is_lost || !self.gauge.has_position();
        let is_further = self.gauge.see(progress.position);
        // Once the image has grown by half of the area, the next loss has nothing to do with the last one.
        let growth = progress.length.saturating_sub(self.length_at_loss);
        if f64::from(growth) > self.gauge.pixels(self.length / 2.0) {
            self.returns = 0;
        }
        if is_fresh {
            (self.is_lost, self.is_settling, self.still_since) = (false, false, None);
            return self.gauge.rest();
        }
        if !is_further {
            return;
        }
        if let Some(since) = self.still_since {
            self.response = (self.seen_until - since).max(0.9 * self.response);
        }
        (self.still_since, self.pushed, self.has_moved, self.last_move) = (None, 0.0, true, self.seen_until);
        if self.gauge.ahead() < -8.0 {
            self.is_settling = true;
        }
        self.speed = (1.12 * self.speed).min(self.top_speed);
        self.room = (1.3 * self.room).min(self.length / 3.0).max(self.least_room);
    }

    fn lose(&mut self, progress: Progress) {
        self.is_lost = true;
        self.length_at_loss = progress.length;
        self.speed = (self.speed / 2.0).max(self.top_speed / 8.0);
        self.room = (self.room / 2.0).max(self.least_room);
        self.credit = 0.0;
        self.go_back(self.gauge.ahead().max(0.0) + self.length / 8.0);
    }

    /// Until when it is known what the page has done. As long as there is no new picture it has done nothing.
    fn known_until(&self, now: f64) -> f64 {
        if self.is_looking || now - self.look_end < MARGIN { self.seen_until } else { now }
    }

    // MARK: Turning

    fn stillness(&self) -> f64 {
        clamped(3.0 * self.response, STILLNESS)
    }

    /// Whether everything that was asked for has come.
    fn is_settled(&self, known: f64) -> bool {
        known - self.last_turn.max(self.last_move) >= clamped(1.5 * self.response, PATIENCE)
    }

    /// The ticks that come at once.
    fn ticks(&self) -> i32 {
        if self.is_coarse { NOTCH } else { 1 }
    }

    /// To be asked many times a second.
    pub fn step(&mut self, now: f64) -> Step {
        let elapsed = (now - self.last_step.unwrap_or(now)).min(0.1);
        let known = self.known_until(now);
        self.last_step = Some(now);
        if self.is_full {
            return Step::Stop(Ending::Full);
        }
        if self.is_lost {
            return self.step_back(now, known);
        }
        if !self.gauge.has_position() {
            return Step::Wait;
        }
        let is_still = self.still_since.is_some_and(|since| known - since >= self.stillness());
        if is_still && self.pushed >= ENOUGH - NEARLY {
            if self.has_moved {
                return Step::Stop(Ending::End);
            }
            if self.is_coarse {
                return Step::Stop(Ending::Stuck);
            }
            // Some programs do nothing at all with less than a whole notch.
            (self.is_coarse, self.still_since, self.pushed) = (true, None, 0.0);
            self.gauge.rest();
        }

        let way = f64::from(self.ticks()) * TICK * self.gauge.factor;
        // A page at rest can always go on by one step, however far a program goes for it.
        let is_resting = self.gauge.asked == 0.0 && !self.is_settling;
        let free = if is_resting { self.free().max(way) } else { self.free() };
        if free < way - NEARLY {
            if self.is_settled(known) {
                self.settle();
            }
            return Step::Wait;
        }
        self.credit = (self.credit + self.speed * elapsed).min(free);
        let steps = ((self.credit + NEARLY) / way).floor();
        if steps < 1.0 {
            return Step::Wait;
        }
        self.credit -= steps * way;
        self.gauge.ask(steps * way / self.gauge.factor);
        self.pushed += steps * way;
        self.still_since = self.still_since.or(Some(now));
        self.last_turn = now;
        Step::Turn(steps as i32 * self.ticks())
    }

    fn settle(&mut self) {
        if self.gauge.moved() <= 0.0 {
            // It is at its end, or it does nothing at the moment and will do all of it at once. Only so much more that
            // every page would move.
            if self.pushed < ENOUGH - NEARLY {
                self.gauge.rest();
            }
            return;
        }
        // Whatever has not come yet may still do so, and together with that it must not go too far.
        let missing = self.gauge.ahead().max(0.0);
        self.gauge.compare();
        if self.gauge.asked == 0.0 && missing > LINE {
            self.room = self.room.min((self.length / 3.0 - missing).max(self.least_room));
        }
        self.is_settling = false;
    }

    /// How far the page may still go before there is another picture of it.
    fn free(&self) -> f64 {
        let ahead = self.gauge.ahead().max(0.0);
        if self.is_settling {
            0.0
        } else if self.gauge.is_untested {
            self.least_room - self.gauge.asked
        } else if self.gauge.factor == 1.0 {
            self.room - ahead
        } else if self.gauge.factor * self.gauge.asked < self.length {
            // Nobody knows exactly how far such a page goes, so this is more careful, and compares again after every
            // length of the area.
            self.room.min(self.length / 5.0) - ahead
        } else {
            0.0
        }
    }

    fn go_back(&mut self, distance: f64) {
        self.returns += 1;
        self.way_back = distance;
    }

    /// Until a picture fits again.
    fn step_back(&mut self, now: f64, known: f64) -> Step {
        if self.returns > MOST_RETURNS {
            return Step::Stop(Ending::Lost);
        }
        if self.way_back < 1.0 {
            if self.is_settled(known) {
                self.go_back(self.length / 4.0);
            }
            return Step::Wait;
        }
        // Who knows whether it really goes less far than it is asked to. If so, it only takes longer.
        let way = f64::from(self.ticks()) * TICK * self.gauge.factor.max(1.0);
        let steps = (self.way_back.min(self.least_room) / way).floor().max(1.0);
        self.way_back -= steps * way;
        self.last_turn = now;
        Step::Turn(-(steps as i32) * self.ticks())
    }
}

/// Single decisions, with made-up progress. Whole pages are in the tests of the turner.
#[cfg(test)]
mod tests {
    use super::*;

    const LENGTH: f64 = 400.0;
    const SCALE: f64 = 2.0;
    /// Pixels that the image has after the first picture.
    const FIRST: u32 = 800;

    /// What somebody was told who has asked 60 times a second for a while: ticks back and forth, and when it has
    /// stopped.
    #[derive(Debug, Default)]
    struct Answers {
        forward: i32,
        back: i32,
        ending: Option<(Ending, f64)>,
    }

    fn ask(pace: &mut Pace, from: f64, to: f64) -> Answers {
        let (mut answers, mut now) = (Answers::default(), from);
        while now < to {
            match pace.step(now) {
                Step::Turn(ticks) if ticks > 0 => answers.forward += ticks,
                Step::Turn(ticks) => answers.back -= ticks,
                Step::Wait => {}
                Step::Stop(ending) => {
                    answers.ending = Some((ending, now));
                    break;
                }
            }
            now += 1.0 / 60.0;
        }
        answers
    }

    fn progress(growth: Growth, position: u32) -> Progress {
        Progress { growth, length: position + FIRST, position }
    }

    /// One that has seen the page.
    fn pace() -> Pace {
        Pace::new(LENGTH, SCALE, Some(progress(Growth::Appended, 0)))
    }

    #[test]
    fn nothing_moves_before_the_first_picture() {
        let answers = ask(&mut Pace::new(LENGTH, SCALE, None), 0.0, 5.0);
        assert!(answers.forward == 0 && answers.ending.is_none());
    }

    /// Somebody is looking at a picture all the time, and nobody knows what is on it.
    #[test]
    fn it_never_gets_too_far_ahead() {
        let mut pace = pace();
        pace.look(0.1);
        let answers = ask(&mut pace, 0.1, 10.0);
        assert!(answers.forward > 0 && f64::from(answers.forward) * TICK <= LENGTH / 3.0 + NEARLY);
        assert!(answers.ending.is_none(), "the page may have moved on that picture");
    }

    /// Every tenth of a second there is a picture with everything that was asked for. Returns the ticks.
    fn go_on(pace: &mut Pace, position: &mut f64, now: &mut f64, rounds: u32) -> i32 {
        let mut sum = 0;
        for _ in 0..rounds {
            let answers = ask(pace, *now, *now + 0.1);
            *now += 0.1;
            *position += SCALE * TICK * f64::from(answers.forward);
            sum += answers.forward;
            pace.look(*now);
            pace.saw(progress(Growth::Appended, *position as u32), *now);
        }
        sum
    }

    #[test]
    fn it_gets_faster_when_it_goes_well_and_slower_when_not() {
        let (mut pace, mut position, mut now) = (pace(), 0.0, 0.0);
        let first = go_on(&mut pace, &mut position, &mut now, 10);
        go_on(&mut pace, &mut position, &mut now, 20);
        let top = go_on(&mut pace, &mut position, &mut now, 10);
        assert!(2 * top > 3 * first && f64::from(top) * TICK <= 900.0, "{first} ticks at first, and then {top}");

        pace.saw(progress(Growth::Lost, position as u32), now);
        let answers = ask(&mut pace, now, now + 0.3);
        now += 0.3;
        assert!(answers.forward == 0 && f64::from(answers.back) * TICK >= LENGTH / 8.0);
        // It fits again, a little before the last one.
        position -= SCALE * TICK * f64::from(answers.back);
        pace.saw(progress(Growth::Unchanged, position as u32), now);
        let careful = go_on(&mut pace, &mut position, &mut now, 4);
        assert!(careful > 0 && 10 * careful < 3 * top, "{careful} ticks afterwards, and {top} before");
    }

    /// At first it tries single ticks, which some programs ignore, and then a whole notch.
    #[test]
    fn what_does_not_move_is_stuck_and_nothing_else() {
        let stuck = ask(&mut pace(), 0.0, 8.0);
        let (ending, time) = stuck.ending.unwrap();
        assert!(ending == Ending::Stuck && stuck.forward == 2 * NOTCH && (3.2..4.5).contains(&time), "{stuck:?}");
        // The user has scrolled here, or it has moved before.
        let mut later = Pace::new(LENGTH, SCALE, Some(progress(Growth::Unchanged, 2400)));
        let end = ask(&mut later, 0.0, 8.0);
        let (ending, time) = end.ending.unwrap();
        assert!(ending == Ending::End && (1.6..2.0).contains(&time), "{end:?}");
    }

    /// The encoder is slow. While it looks at a picture nobody knows whether the page has moved.
    #[test]
    fn it_waits_for_the_picture_that_somebody_is_looking_at() {
        let mut pace = pace();
        let before = ask(&mut pace, 0.0, 0.3);
        pace.look(0.3);
        let meanwhile = ask(&mut pace, 0.3, 4.0);
        pace.saw(progress(Growth::Appended, 60), 4.0);
        let after = ask(&mut pace, 4.0, 4.5);
        assert!([&before, &meanwhile, &after].iter().all(|answers| answers.ending.is_none()));
        assert!(before.forward == 1 && meanwhile.forward == 0 && after.forward > 0);
    }

    #[test]
    fn a_full_image_stops_it_at_once() {
        let mut pace = pace();
        pace.saw(progress(Growth::Full, 0), 1.0);
        assert_eq!(ask(&mut pace, 1.0, 2.0).ending, Some((Ending::Full, 1.0)));
    }

    /// Whoever has scrolled too fast by hand and then presses the button begins with the way back.
    #[test]
    fn it_begins_with_the_way_back() {
        let mut pace = Pace::new(LENGTH, SCALE, Some(progress(Growth::Lost, 2000)));
        let before = ask(&mut pace, 0.0, 0.5);
        pace.saw(progress(Growth::Unchanged, 1900), 0.5);
        let after = ask(&mut pace, 0.5, 1.2);
        assert!(before.back > 0 && before.forward == 0);
        assert!(after.back == 0 && after.forward > 0);
    }

    #[test]
    fn it_does_not_go_back_forever() {
        let mut pace = pace();
        pace.saw(progress(Growth::Lost, 0), 0.0);
        let answers = ask(&mut pace, 0.0, 20.0);
        assert!(answers.ending.is_some_and(|(ending, _)| ending == Ending::Lost));
        assert!((LENGTH..2.0 * LENGTH).contains(&(f64::from(answers.back) * TICK)), "{answers:?}");
    }
}
