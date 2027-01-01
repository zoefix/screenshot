//! What the sounds of a movie are called in its file, so that they can be told apart when it is all that is left.

use screenshot_recording::Sound;

const MICROPHONE: &str = "Microphone";

pub fn name(sound: Sound) -> &'static str {
    match sound {
        Sound::System => "System",
        Sound::Microphone => MICROPHONE,
    }
}

/// Any other sound is one of the computer.
pub fn sound(name: &str) -> Sound {
    if name == MICROPHONE { Sound::Microphone } else { Sound::System }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_lead_back_to_their_sounds() {
        for kind in [Sound::System, Sound::Microphone] {
            assert_eq!(sound(name(kind)), kind);
        }
        assert_eq!(sound(""), Sound::System);
    }
}
