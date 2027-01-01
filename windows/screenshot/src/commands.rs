//! What the user can ask for: with a hot key, from the menu, in the settings, or by starting the program once more.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    /// Select an area, a window or a part of one.
    Capture,
    /// Click on a window.
    Window,
    /// The monitor with the pointer, at once.
    Screen,
    /// The same area as the last time, at once.
    Repeat,
    /// Select after so many seconds.
    Delayed(u32),
    /// Select something that is to be read.
    Text,
    OpenFolder,
    History,
    /// One of the last captures, in the editor.
    Recent(u32),
    /// What is to be done with the image on the clipboard.
    ClipboardEdit,
    ClipboardPin,
    ClipboardText,
    /// All pinned images, for a while or for good.
    HidePins,
    ShowPins,
    ClosePins,
    Settings,
    Update,
    Quit,
}

/// How many of the last captures the menu has.
pub const RECENT: u32 = 10;

impl Command {
    /// For a message to another process.
    pub fn number(self) -> usize {
        match self {
            Self::Capture => 1,
            Self::Window => 2,
            Self::Screen => 3,
            Self::Repeat => 4,
            Self::OpenFolder => 5,
            Self::Settings => 6,
            Self::Update => 7,
            Self::Quit => 8,
            Self::Text => 9,
            Self::History => 10,
            Self::ClipboardEdit => 11,
            Self::ClipboardPin => 12,
            Self::ClipboardText => 13,
            Self::HidePins => 14,
            Self::ShowPins => 15,
            Self::ClosePins => 16,
            Self::Recent(index) => 50 + index as usize,
            Self::Delayed(seconds) => 100 + seconds as usize,
        }
    }

    pub fn from_number(number: usize) -> Option<Self> {
        Some(match number {
            1 => Self::Capture,
            2 => Self::Window,
            3 => Self::Screen,
            4 => Self::Repeat,
            5 => Self::OpenFolder,
            6 => Self::Settings,
            7 => Self::Update,
            8 => Self::Quit,
            9 => Self::Text,
            10 => Self::History,
            11 => Self::ClipboardEdit,
            12 => Self::ClipboardPin,
            13 => Self::ClipboardText,
            14 => Self::HidePins,
            15 => Self::ShowPins,
            16 => Self::ClosePins,
            50..60 => Self::Recent(number as u32 - 50),
            101..=160 => Self::Delayed(number as u32 - 100),
            _ => return None,
        })
    }

    pub fn from_argument(argument: &str) -> Option<Self> {
        Some(match argument {
            "--capture" => Self::Capture,
            "--window" => Self::Window,
            "--screen" => Self::Screen,
            "--repeat" => Self::Repeat,
            "--text" => Self::Text,
            "--history" => Self::History,
            "--settings" => Self::Settings,
            "--quit" => Self::Quit,
            _ => return None,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arrives_as_it_was_sent() {
        use Command::*;
        let first =
            [Capture, Window, Screen, Repeat, Delayed(1), Delayed(60), Text, OpenFolder, Settings, Update, Quit];
        let second = [History, Recent(0), Recent(RECENT - 1), ClipboardEdit, ClipboardPin, ClipboardText];
        for command in first.into_iter().chain(second).chain([HidePins, ShowPins, ClosePins]) {
            assert_eq!(Command::from_number(command.number()), Some(command));
        }
        assert_eq!(Command::from_number(0), None);
        assert_eq!(Command::from_number(161), None);
        assert_eq!(Command::from_argument("--delete-everything"), None);
    }
}
