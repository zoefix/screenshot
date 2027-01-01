//! What can be chosen about a recording. Each choice is one of the settings and counts at once, also in the settings
//! themselves and for the next recording.

use screenshot_settings::{
    CameraCorner, CameraShape as Shape, ImageScale, RecordFormat, Settings, ShownKeys as Shown, key,
};

/// Names each choice with the type of its value and with its setting.
macro_rules! changes {
    ($($(#[$note:meta])* $name:ident($kind:ty) = $key:ident,)*) => {
        #[derive(Debug, Clone, PartialEq)]
        pub enum Change {
            $($(#[$note])* $name($kind),)*
        }

        impl Change {
            /// Writes it down. Returns the name of the setting.
            pub fn apply(self, settings: &mut Settings) -> &'static str {
                match self {
                    $(Self::$name(value) => {
                        settings.set(&key::$key, value);
                        key::$key.name
                    })*
                }
            }

            /// Whether that is so already.
            pub fn is_on(&self, settings: &Settings) -> bool {
                match self {
                    $(Self::$name(value) => settings.get(&key::$key) == *value,)*
                }
            }
        }
    };
}

changes! {
    SystemSound(bool) = RECORDS_SYSTEM_SOUND,
    Microphone(bool) = RECORDS_MICROPHONE,
    /// An identifier, or an empty text for the one that the system prefers.
    WhichMicrophone(String) = MICROPHONE,
    Pointer(bool) = RECORDS_POINTER,
    Clicks(bool) = SHOWS_CLICKS,
    Keys(Shown) = SHOWN_KEYS,
    Camera(bool) = SHOWS_CAMERA,
    /// As for the microphone.
    WhichCamera(String) = CAMERA,
    CameraShape(Shape) = CAMERA_SHAPE,
    /// The diameter in points.
    CameraSize(f64) = CAMERA_SIZE,
    CameraPlace(CameraCorner) = CAMERA_CORNER,
    CameraIsMirrored(bool) = CAMERA_IS_MIRRORED,
    Format(RecordFormat) = RECORD_FORMAT,
    Rate(u32) = RECORD_RATE,
    Scale(ImageScale) = RECORD_SCALE,
    /// In seconds, 0 for none.
    Countdown(u32) = COUNTDOWN,
    /// What is drawn goes away by itself.
    Fading(bool) = DRAWING_FADES,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_is_a_setting() {
        let mut settings = Settings::default();
        let changes = [
            Change::SystemSound(false),
            Change::Microphone(true),
            Change::WhichMicrophone("desk".into()),
            Change::Keys(Shown::All),
            Change::CameraPlace(CameraCorner::TopLeft),
            Change::CameraSize(220.0),
            Change::Format(RecordFormat::Gif),
            Change::Rate(30),
            Change::Countdown(0),
            Change::Fading(true),
        ];
        for change in changes {
            assert!(!change.is_on(&settings), "{change:?}");
            let name = change.clone().apply(&mut settings);
            assert!(name.starts_with("record.") && change.is_on(&settings), "{name}");
        }
        assert_eq!(settings.get(&key::MICROPHONE), "desk");
        // Nobody can choose what a setting does not allow.
        Change::CameraSize(9000.0).apply(&mut settings);
        assert!(Change::CameraSize(480.0).is_on(&settings));
    }
}
