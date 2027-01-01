//! What other programs ask for with an address. Any web page can open one, so this door is not as wide as that of the
//! user.

use std::time::Instant;

use screenshot_settings::key;
use windows::core::Result;

use super::App;
use crate::address::MOST;
use crate::commands::Command;
use crate::monitors;
use crate::notice::Offer;
use crate::report::now;
use crate::texts;

/// What the second parameter of a command says: nothing about one of the user, and after how many seconds somebody
/// wants it who has come with an address.
pub fn wait_of_guest(parameter: isize) -> Option<u32> {
    (parameter != 0).then(|| u32::try_from(parameter.saturating_sub(1)).unwrap_or(0).min(MOST))
}

/// The other way around.
pub fn parameter_for(guest: Option<u32>) -> isize {
    guest.map_or(0, |seconds| seconds as isize + 1)
}

impl App {
    /// Does what somebody has asked for with an address, unless it would disturb. Nobody hears about that, because
    /// whoever asks may be anybody.
    pub(super) fn let_in(&mut self, command: Command, seconds: u32) -> Result<()> {
        let is_filming = self.filming.is_some() && command != Command::StopRecording;
        let is_learning = self.studio.is_some() && !self.settings.get(&key::GUIDE_DONE);
        let is_selecting = self.visit.is_some() || self.countdown.is_some() || self.roll.is_some();
        if !self.door.opens(Instant::now(), is_selecting || is_filming || is_learning) {
            self.report.say("refused", &[now()]);
            return Ok(());
        }
        match command {
            _ if seconds > 0 => self.count_down(seconds, command),
            Command::ClipboardTranslate => self.ask_about_clipboard(),
            _ => self.perform(command),
        }
    }

    /// What is on the clipboard may have nothing to do with whoever asks. Nobody elsewhere gets to see it until the
    /// user has said so.
    fn ask_about_clipboard(&mut self) -> Result<()> {
        let Some(name) = self.translation.outsider(&self.settings) else {
            return self.perform(Command::ClipboardTranslate);
        };
        let monitor = self.monitor_at(monitors::pointer());
        self.say_on(&texts::TRANSLATE_GUEST.with(name), Some(Offer::Translate), monitor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_guest_can_be_told_from_the_user() {
        assert_eq!(wait_of_guest(parameter_for(None)), None);
        for seconds in [0, 1, MOST] {
            assert_eq!(wait_of_guest(parameter_for(Some(seconds))), Some(seconds));
        }
        // Any program can send anything.
        assert_eq!((wait_of_guest(-5), wait_of_guest(1000)), (Some(0), Some(MOST)));
        assert_eq!((wait_of_guest(isize::MIN), wait_of_guest(isize::MAX)), (Some(0), Some(0)));
    }
}
