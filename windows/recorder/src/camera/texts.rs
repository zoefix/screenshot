//! What the menu of the camera says. The program that stays open knows the language of the user, and passes the texts
//! on.

use std::collections::BTreeMap;

use screenshot_settings::read_message;

/// The keys of all texts that are needed, as in `spec/strings`, and what they say if nobody has passed them on.
const USUAL: &[(&str, &str)] = &[
    ("record.camera.corner", "Position"),
    ("record.camera.corner.bottomLeft", "Bottom left"),
    ("record.camera.corner.bottomRight", "Bottom right"),
    ("record.camera.corner.topLeft", "Top left"),
    ("record.camera.corner.topRight", "Top right"),
    ("record.camera.hide", "Turn camera off"),
    ("record.camera.mirrored", "Mirrored"),
    ("record.camera.picture", "Picture from your camera"),
    ("record.camera.shape.circle", "Circle"),
    ("record.camera.shape.square", "Square"),
    ("record.camera.size", "Size"),
    ("record.camera.size.huge", "Extra large"),
    ("record.camera.size.large", "Large"),
    ("record.camera.size.medium", "Medium"),
    ("record.camera.size.small", "Small"),
    ("studio.recording.microphone.system", "System default"),
];

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Texts(BTreeMap<String, String>);

impl Texts {
    /// `json` is an object with the keys and texts. Whatever makes no sense is as good as nothing.
    pub fn read(json: &str) -> Self {
        Self(read_message(&mut json.as_bytes()).ok().flatten().unwrap_or_default())
    }

    /// Without any character that ends a text for the system.
    pub fn get(&self, key: &str) -> String {
        let usual = || USUAL.iter().find(|(known, _)| *known == key).map_or("", |(_, text)| *text);
        self.0.get(key).map_or_else(usual, String::as_str).replace('\0', "")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_texts_are_in_english() {
        let texts = Texts::read(r#"{"record.camera.size": "大小", "record.camera.hide": "關閉\u0000相機"}"#);
        assert_eq!(texts.get("record.camera.size"), "大小");
        assert_eq!(texts.get("record.camera.hide"), "關閉相機");
        assert_eq!(texts.get("record.camera.mirrored"), "Mirrored");
        assert_eq!(texts.get("something else"), "");
        assert_eq!(Texts::read("nonsense"), Texts::default());
        assert!(USUAL.is_sorted());
    }
}
