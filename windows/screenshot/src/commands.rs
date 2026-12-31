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
    OpenFolder,
    Settings,
    Update,
    Quit,
}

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
        for command in [Capture, Window, Screen, Repeat, Delayed(1), Delayed(60), OpenFolder, Settings, Update, Quit] {
            assert_eq!(Command::from_number(command.number()), Some(command));
        }
        assert_eq!(Command::from_number(0), None);
        assert_eq!(Command::from_number(161), None);
        assert_eq!(Command::from_argument("--delete-everything"), None);
    }
}
