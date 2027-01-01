//! What other programs may ask of the app, written as an address such as `screenshot://capture/area?delay=3`. Any web page can open
//! one, so there are only these few: no path, no text and no key has a place in them.

use crate::commands::Command;

const SCHEME: &str = "screenshot://";
const DELAY: &str = "?delay=";
/// In seconds.
const MOST: u32 = 60;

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
    let find = |list: &[(&str, Command)], wish: &str| {
        list.iter().find(|(name, _)| *name == wish).map(|(_, command)| *command)
    };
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_all_of_them() {
        for (name, command) in CAPTURES.into_iter().chain(OTHERS) {
            assert_eq!(read(&format!("screenshot://{name}")), Some((command, 0)), "{name}");
        }
        assert_eq!(read("screenshot://capture/area?delay=3"), Some((Command::Capture, 3)));
        assert_eq!(read("screenshot://capture/translation?delay=60"), Some((Command::Translate, 60)));
    }

    #[test]
    fn nothing_else_gets_through() {
        for address in [
            "",
            "screenshot:",
            "screenshot://",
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
            "screenshot://quit",
            "screenshot://capture/area\" --quit",
            "https://capture/area",
            "--quit",
        ] {
            assert_eq!(read(address), None, "{address}");
        }
    }
}
