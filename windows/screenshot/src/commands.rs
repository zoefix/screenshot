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
    /// Select something that is to be translated, right where it is.
    Translate,
    OpenFolder,
    History,
    /// One of the last captures, in the editor.
    Recent(u32),
    /// What is to be done with the image on the clipboard.
    ClipboardEdit,
    ClipboardPin,
    ClipboardText,
    ClipboardTranslate,
    /// Gives the keyboard to a thumbnail, a pinned image or whatever else lies above all windows.
    FloatingWindow,
    /// All pinned images, for a while or for good.
    HidePins,
    ShowPins,
    ClosePins,
    /// Goes on with whatever comes next: to choose what is recorded, to begin, and to end it.
    Record,
    StopRecording,
    /// Or goes on with it.
    PauseRecording,
    RestartRecording,
    /// Nobody wants the movie, or nobody wants to make one after all.
    DiscardRecording,
    /// Begins or ends drawing on the live screen.
    Draw,
    /// Gives the keyboard to the controls of a recording.
    RecordControls,
    /// Keeps the last seconds of a screen from now on, or not any more.
    Replay,
    SaveReplay,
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
            Self::Record => 17,
            Self::StopRecording => 18,
            Self::PauseRecording => 19,
            Self::RestartRecording => 20,
            Self::DiscardRecording => 21,
            Self::Draw => 22,
            Self::RecordControls => 23,
            Self::Replay => 24,
            Self::SaveReplay => 25,
            Self::Translate => 26,
            Self::ClipboardTranslate => 27,
            Self::FloatingWindow => 28,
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
            17 => Self::Record,
            18 => Self::StopRecording,
            19 => Self::PauseRecording,
            20 => Self::RestartRecording,
            21 => Self::DiscardRecording,
            22 => Self::Draw,
            23 => Self::RecordControls,
            24 => Self::Replay,
            25 => Self::SaveReplay,
            26 => Self::Translate,
            27 => Self::ClipboardTranslate,
            28 => Self::FloatingWindow,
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
            "--translation" => Self::Translate,
            "--record" => Self::Record,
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
        let third = [HidePins, ShowPins, ClosePins, Record, StopRecording, PauseRecording, RestartRecording];
        let fourth = [DiscardRecording, Draw, RecordControls, Replay, SaveReplay, Translate, ClipboardTranslate];
        for command in first.into_iter().chain(second).chain(third).chain(fourth).chain([FloatingWindow]) {
            assert_eq!(Command::from_number(command.number()), Some(command));
        }
        assert_eq!(Command::from_number(0), None);
        assert_eq!(Command::from_number(161), None);
        assert_eq!(Command::from_argument("--translation"), Some(Translate));
        assert_eq!(Command::from_argument("--delete-everything"), None);
    }
}
