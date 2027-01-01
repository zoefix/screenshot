//! How a long image is going, and what the panel says about it.

use screenshot_output::{Growth, Progress};

use super::turning::Ending;

/// The last pictures of a page that has just stopped may still be on their way for so many seconds.
const ECHO: f64 = 1.0;

/// What there is to say. Each of them is a text in the language of the user.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Words {
    /// What to do first.
    Begin,
    /// To go on, and how to end it.
    Going,
    /// The page turns by itself.
    Turning,
    /// It was too fast.
    Lost,
    /// It cannot get any longer.
    Full,
    /// Why the page does not turn by itself any more.
    Stopped(Ending),
    Finishing,
}

#[derive(Debug, Clone, Default)]
pub struct State {
    /// Of the last picture.
    pub progress: Option<Progress>,
    /// The length of the image with the first picture alone.
    first: u32,
    /// To the right instead of down.
    pub is_sideways: bool,
    /// The page turns by itself.
    pub is_playing: bool,
    pub is_finishing: bool,
    /// Why it has stopped, and when, as long as nothing else has happened since.
    ending: Option<(Ending, f64)>,
}

impl State {
    /// The pictures so far were put together the other way, so it begins anew.
    pub fn turn(&mut self) {
        *self = Self { is_sideways: !self.is_sideways, ..Self::default() };
    }

    pub fn play(&mut self) {
        (self.is_playing, self.ending) = (true, None);
    }

    /// `now` is in seconds.
    pub fn stop(&mut self, ending: Ending, now: f64) {
        (self.is_playing, self.ending) = (false, Some((ending, now)));
    }

    pub fn finish(&mut self) {
        (self.is_playing, self.is_finishing, self.ending) = (false, true, None);
    }

    pub fn saw(&mut self, progress: Progress, now: f64) {
        if self.progress.replace(progress).is_none() {
            self.first = progress.length;
        }
        // The user scrolls by hand, so it does not matter any more why the page has stopped.
        let has_gone_on = |(ending, time): &mut (Ending, f64)| {
            let is_same = progress.growth == Growth::Lost && *ending == Ending::Lost;
            now - *time > ECHO && progress.growth != Growth::Unchanged && !is_same
        };
        self.ending.take_if(has_gone_on);
    }

    /// In pixels along the way.
    pub fn length(&self) -> Option<u32> {
        self.progress.map(|progress| progress.length)
    }

    /// Whether the words say something that the user does not expect, or has just asked for.
    pub fn has_news(&self) -> bool {
        self.is_playing || self.is_finishing || self.ending.is_some() || self.words().1
    }

    /// The second one says whether something has to be done about it.
    pub fn words(&self) -> (Words, bool) {
        if self.is_finishing {
            return (Words::Finishing, false);
        }
        if self.is_playing {
            return (Words::Turning, false);
        }
        if let Some((ending, _)) = self.ending {
            return (Words::Stopped(ending), ending.is_warning());
        }
        match self.progress {
            Some(Progress { growth: Growth::Lost, .. }) => (Words::Lost, true),
            Some(Progress { growth: Growth::Full, .. }) => (Words::Full, true),
            // One picture is there right away, but that is not a long image yet.
            Some(Progress { length, .. }) if length > self.first => (Words::Going, false),
            _ => (Words::Begin, false),
        }
    }
}

/// With a mark between the thousands, as all four languages have it.
pub fn grouped(number: u32) -> String {
    let digits = number.to_string();
    let mut text = String::new();
    for (index, digit) in digits.char_indices() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            text.push(',');
        }
        text.push(digit);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    fn progress(growth: Growth, length: u32) -> Progress {
        Progress { growth, length, position: 0 }
    }

    #[test]
    fn says_what_to_do_next() {
        let mut state = State::default();
        assert_eq!(state.words(), (Words::Begin, false));
        state.saw(progress(Growth::Appended, 800), 0.0);
        assert_eq!((state.words(), state.length()), ((Words::Begin, false), Some(800)), "nothing has moved yet");
        assert!(!state.has_news());
        for (growth, length, words) in [
            (Growth::Appended, 900, (Words::Going, false)),
            (Growth::Unchanged, 900, (Words::Going, false)),
            (Growth::Lost, 900, (Words::Lost, true)),
            (Growth::Appended, 1000, (Words::Going, false)),
            (Growth::Full, 1000, (Words::Full, true)),
        ] {
            state.saw(progress(growth, length), 1.0);
            assert_eq!(state.words(), words);
            assert_eq!(state.has_news(), words.1, "everything else goes on as before");
        }
        state.finish();
        assert_eq!(state.words(), (Words::Finishing, false));
    }

    #[test]
    fn says_why_it_has_stopped_until_it_goes_on() {
        let mut state = State::default();
        state.saw(progress(Growth::Appended, 800), 0.0);
        state.play();
        assert_eq!(state.words(), (Words::Turning, false));
        state.stop(Ending::Covered, 10.0);
        assert!(!state.is_playing && state.has_news());
        // The last pictures were on their way already.
        state.saw(progress(Growth::Appended, 900), 10.5);
        assert_eq!(state.words(), (Words::Stopped(Ending::Covered), true));
        state.saw(progress(Growth::Unchanged, 900), 12.0);
        assert_eq!(state.words(), (Words::Stopped(Ending::Covered), true));
        state.saw(progress(Growth::Appended, 950), 13.0);
        assert_eq!(state.words(), (Words::Going, false));

        state.stop(Ending::Lost, 20.0);
        state.saw(progress(Growth::Lost, 950), 22.0);
        assert_eq!(state.words(), (Words::Stopped(Ending::Lost), true), "that is nothing new");
        state.stop(Ending::Paused, 30.0);
        assert_eq!(state.words(), (Words::Stopped(Ending::Paused), false));
    }

    #[test]
    fn another_direction_is_a_new_beginning() {
        let mut state = State::default();
        state.saw(progress(Growth::Appended, 800), 0.0);
        state.saw(progress(Growth::Lost, 900), 1.0);
        state.turn();
        assert!(state.is_sideways && state.progress.is_none() && state.words() == (Words::Begin, false));
        state.turn();
        assert!(!state.is_sideways);
    }

    #[test]
    fn large_numbers_are_easy_to_read() {
        for (number, text) in [(0, "0"), (999, "999"), (1000, "1,000"), (12_345, "12,345"), (1_234_567, "1,234,567")] {
            assert_eq!(grouped(number), text);
        }
    }
}
