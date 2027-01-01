//! What can be done with a translation as a whole, by key, by button or from the menu.

/// What is shown of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Original,
    Translation,
    /// Next to each other.
    Both,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command {
    Show(Mode),
    CopyPicture,
    CopyText,
    Save,
    Pin,
    Edit,
    /// Opens the menu with the languages.
    Languages,
    Settings,
    /// Everything there is to do, in a menu.
    Menu,
    /// Opens the block that Tab has reached, or copies the picture and closes everything.
    Confirm,
    /// Closes whatever was opened last.
    StepBack,
    Close,
    /// To the next block, or to the one before.
    Walk {
        is_forward: bool,
    },
    /// In pixels.
    Move(i32, i32),
}

/// The numbers that Windows gives to keys. Those of letters and digits are their characters.
mod code {
    pub const TAB: u16 = 0x09;
    pub const RETURN: u16 = 0x0D;
    pub const ESCAPE: u16 = 0x1B;
    pub const LEFT: u16 = 0x25;
    pub const UP: u16 = 0x26;
    pub const RIGHT: u16 = 0x27;
    pub const DOWN: u16 = 0x28;
    /// The key for the menu.
    pub const APPS: u16 = 0x5D;
    /// On the block with numbers, where 1 to 3 follow each other as well.
    pub const PAD: u16 = 0x60;
    pub const PAD_END: u16 = 0x63;
    pub const F10: u16 = 0x79;
}

impl Mode {
    pub const ALL: [Self; 3] = [Self::Original, Self::Translation, Self::Both];

    /// What is on its key.
    pub fn key(self) -> &'static str {
        match self {
            Self::Original => "1",
            Self::Translation => "2",
            Self::Both => "3",
        }
    }
}

impl Command {
    /// What a key means. Nothing for one that has nothing to do with this.
    pub fn of(key: u16, is_control: bool, is_shift: bool) -> Option<Self> {
        let is_printed = |code: &u8| code.is_ascii_uppercase() || code.is_ascii_digit();
        let letter = u8::try_from(key).ok().filter(is_printed).map(char::from);
        if is_control {
            return match letter? {
                'C' if is_shift => Some(Self::CopyText),
                'C' => Some(Self::CopyPicture),
                'S' => Some(Self::Save),
                'W' => Some(Self::Close),
                _ => None,
            };
        }
        let step = if is_shift { 10 } else { 1 };
        Some(match key {
            code::ESCAPE => Self::StepBack,
            code::RETURN => Self::Confirm,
            code::TAB => Self::Walk { is_forward: !is_shift },
            code::LEFT => Self::Move(-step, 0),
            code::RIGHT => Self::Move(step, 0),
            code::UP => Self::Move(0, -step),
            code::DOWN => Self::Move(0, step),
            code::APPS => Self::Menu,
            code::F10 if is_shift => Self::Menu,
            code::PAD..=code::PAD_END => {
                let index = usize::from(key - code::PAD).checked_sub(1)?;
                Self::Show(*Mode::ALL.get(index)?)
            }
            _ => match letter? {
                'S' => Self::Save,
                'P' => Self::Pin,
                'E' => Self::Edit,
                'L' => Self::Languages,
                digit => Self::Show(*Mode::ALL.iter().find(|mode| mode.key().starts_with(digit))?),
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_mean_what_they_mean_everywhere() {
        let letter = |letter: u8| u16::from(letter);
        for (key, is_control, is_shift, wanted) in [
            (letter(b'S'), false, false, Some(Command::Save)),
            (letter(b'P'), false, false, Some(Command::Pin)),
            (letter(b'E'), false, false, Some(Command::Edit)),
            (letter(b'L'), false, false, Some(Command::Languages)),
            (letter(b'1'), false, false, Some(Command::Show(Mode::Original))),
            (letter(b'2'), false, false, Some(Command::Show(Mode::Translation))),
            (letter(b'3'), false, false, Some(Command::Show(Mode::Both))),
            (0x61, false, false, Some(Command::Show(Mode::Original))),
            (0x63, false, false, Some(Command::Show(Mode::Both))),
            (0x60, false, false, None),
            (letter(b'C'), true, false, Some(Command::CopyPicture)),
            (letter(b'C'), true, true, Some(Command::CopyText)),
            (letter(b'S'), true, false, Some(Command::Save)),
            (letter(b'W'), true, false, Some(Command::Close)),
            (code::ESCAPE, false, false, Some(Command::StepBack)),
            (code::RETURN, false, false, Some(Command::Confirm)),
            (code::TAB, false, false, Some(Command::Walk { is_forward: true })),
            (code::TAB, false, true, Some(Command::Walk { is_forward: false })),
            (code::RIGHT, false, false, Some(Command::Move(1, 0))),
            (code::UP, false, true, Some(Command::Move(0, -10))),
            (code::APPS, false, false, Some(Command::Menu)),
            (code::F10, false, true, Some(Command::Menu)),
            (code::F10, false, false, None),
            (letter(b'X'), false, false, None),
            (letter(b'C'), false, false, None),
            (letter(b'4'), false, false, None),
            (letter(b'Q'), true, false, None),
            (code::TAB, true, false, None),
        ] {
            assert_eq!(Command::of(key, is_control, is_shift), wanted, "{key:#x}");
        }
    }
}
