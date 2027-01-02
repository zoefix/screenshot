//! What other programs may ask of the app, written as an address such as `screenshot://capture/area?delay=3`. Any web page can open
//! one, so there are only these few: no path, no text and no key has a place in them.

use std::time::{Duration, Instant};

use crate::commands::Command;

const SCHEME: &str = "screenshot://";
const DELAY: &str = "?delay=";
/// In seconds.
pub const MOST: u32 = 60;
/// Between two of them. Nobody can keep the user from working with many at a time.
const PAUSE: Duration = Duration::from_millis(500);

const CAPTURES: [(&str, Command); 6] = [
    ("capture/area", Command::Capture),
    ("capture/window", Command::Window),
    ("capture/screen", Command::Screen),
    ("capture/last", Command::Repeat),
    ("capture/text", Command::Text),
    ("capture/translation", Command::Translate),
];

const OTHERS: [(&str, Command); 9] = [
    // Lets the user select what to record. The recording itself only begins with its own button.
    ("capture/recording", Command::Record),
    ("recording/stop", Command::StopRecording),
    ("replay/save", Command::SaveReplay),
    ("clipboard/edit", Command::ClipboardEdit),
    ("clipboard/pin", Command::ClipboardPin),
    ("clipboard/text", Command::ClipboardText),
    ("clipboard/translation", Command::ClipboardTranslate),
    ("history", Command::History),
    ("settings", Command::Settings),
];

/// What an address asks for, and after how many seconds. None for everything that is not, letter by letter, one of the addresses
/// above.
pub fn read(address: &str) -> Option<(Command, u32)> {
    let wish = address.strip_prefix(SCHEME)?;
    // Windows takes an address with a single part for that of a server, and adds a slash on the way.
    let wish = wish.strip_suffix('/').filter(|part| !part.contains('/')).unwrap_or(wish);
    let find =
        |list: &[(&str, Command)], wish: &str| list.iter().find(|(name, _)| *name == wish).map(|(_, command)| *command);
    if let Some(command) = find(&CAPTURES, wish).or_else(|| find(&OTHERS, wish)) {
        return Some((command, 0));
    }
    let (wish, seconds) = wish.split_once(DELAY)?;
    let is_plain = (1..=2).contains(&seconds.len())
        && seconds.bytes().all(|byte| byte.is_ascii_digit())
        && !seconds.starts_with('0');
    let seconds = seconds.parse().ok().filter(|seconds| is_plain && *seconds <= MOST)?;
    Some((find(&CAPTURES, wish)?, seconds))
}

/// Decides who may come in.
#[derive(Debug, Default)]
pub struct Door {
    last: Option<Instant>,
}

impl Door {
    /// Only who comes in counts, so that nobody can keep others out by knocking.
    pub fn opens(&mut self, now: Instant, is_busy: bool) -> bool {
        let is_too_soon = self.last.is_some_and(|last| now.saturating_duration_since(last) < PAUSE);
        let opens = !is_too_soon && !is_busy;
        if opens {
            self.last = Some(now);
        }
        opens
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_at_a_time_and_not_too_often() {
        let (mut door, start) = (Door::default(), Instant::now());
        let after = |milliseconds: u64| start + Duration::from_millis(milliseconds);
        assert!(!door.opens(after(0), true), "the user is in the middle of something");
        assert!(door.opens(after(10), false) && !door.opens(after(20), false));
        // Those who were sent away do not make it take longer.
        assert!(!door.opens(after(400), false) && door.opens(after(510), false));
    }

    #[test]
    fn knows_all_of_them() {
        for (name, command) in CAPTURES.into_iter().chain(OTHERS) {
            assert_eq!(read(&format!("screenshot://{name}")), Some((command, 0)), "{name}");
        }
        // As they arrive when somebody opens them.
        assert_eq!(read("screenshot://settings/"), Some((Command::Settings, 0)));
        assert_eq!(read("screenshot://history/"), Some((Command::History, 0)));
        assert_eq!(read("screenshot://capture/area?delay=3"), Some((Command::Capture, 3)));
        assert_eq!(read("screenshot://capture/translation?delay=60"), Some((Command::Translate, 60)));
    }

    #[test]
    fn nothing_else_gets_through() {
        for address in [
            "",
            "screenshot:",
            "screenshot://",
            "screenshot:///",
            "screenshot:capture/area",
            "Screenshot://capture/area",
            "screenshot://capture/area/",
            "screenshot://capture/area ",
            "screenshot://capture/area?delay=",
            "screenshot://capture/area?delay=0",
            "screenshot://capture/area?delay=03",
            "screenshot://capture/area?delay=61",
            "screenshot://capture/area?delay=+3",
            "screenshot://capture/area?delay=3&delay=4",
            "screenshot://capture/recording?delay=3",
            "screenshot://settings?delay=3",
            "screenshot://settings/?delay=3",
            "screenshot://settings//",
            "screenshot://capture/",
            "screenshot://quit/",
            "screenshot://quit",
            "screenshot://capture/area\" --quit",
            "https://capture/area",
            "--quit",
        ] {
            assert_eq!(read(address), None, "{address}");
        }
    }
}
