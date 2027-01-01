//! The texts of the program in the language of the user. They come from `spec/strings`, like those of the other platforms.

use std::sync::atomic::{AtomicUsize, Ordering};

use screenshot_settings::Language;
use windows::Win32::Globalization::{GetUserPreferredUILanguages, MUI_LANGUAGE_NAME};
use windows::core::PWSTR;

include!(concat!(env!("OUT_DIR"), "/texts.rs"));

/// Traditional Chinese, Simplified Chinese, English and Japanese.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Text([&'static str; 4]);

const ENGLISH: usize = 2;
/// BCP 47, in the same order.
const TAGS: [&str; 4] = ["zh-Hant", "zh-Hans", "en", "ja"];
/// Which of them is shown.
static CURRENT: AtomicUsize = AtomicUsize::new(ENGLISH);

pub fn use_language(language: Language) {
    let index = match language {
        Language::System => preferred().iter().find_map(|name| index(name)).unwrap_or(ENGLISH),
        chosen => index(chosen.text()).unwrap_or(ENGLISH),
    };
    CURRENT.store(index, Ordering::Relaxed);
}

/// BCP 47: the language that is shown.
pub fn language() -> &'static str {
    TAGS[CURRENT.load(Ordering::Relaxed)]
}

impl Text {
    pub fn get(self) -> &'static str {
        self.0[CURRENT.load(Ordering::Relaxed)]
    }

    /// Puts something in the place of the first `%@` or `%d`.
    pub fn with(self, part: &str) -> String {
        self.with_all(&[part])
    }

    /// The same for several of them, one after the other. What is put in is never looked at again.
    pub fn with_all(self, parts: &[&str]) -> String {
        let (mut text, mut rest) = (String::new(), self.get());
        for part in parts {
            let Some(at) = [rest.find("%@"), rest.find("%d")].into_iter().flatten().min() else { break };
            text.push_str(&rest[..at]);
            text.push_str(part);
            rest = &rest[at + 2..];
        }
        text + rest
    }

    /// The one with this key, for what other programs report.
    pub fn by_key(key: &str) -> Option<Self> {
        BY_KEY.iter().find(|(known, _)| *known == key).map(|(_, text)| *text)
    }
}

fn index(language: &str) -> Option<usize> {
    let name = language.to_ascii_lowercase();
    let mut parts = name.split('-');
    match parts.next()? {
        "zh" => {
            let is_traditional = parts.any(|part| matches!(part, "hant" | "tw" | "hk" | "mo"));
            Some(if is_traditional { 0 } else { 1 })
        }
        "en" => Some(ENGLISH),
        "ja" => Some(3),
        _ => None,
    }
}

/// The languages that the user prefers for the interface, the best one first.
pub fn preferred() -> Vec<String> {
    let (mut count, mut length) = (0, 0);
    // SAFETY: The second call gets a buffer of the length that the first one has asked for.
    let units = unsafe {
        let _ = GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, None, &mut length);
        let mut units = vec![0_u16; length as usize];
        let buffer = PWSTR(units.as_mut_ptr());
        let _ = GetUserPreferredUILanguages(MUI_LANGUAGE_NAME, &mut count, Some(buffer), &mut length);
        units
    };
    units.split(|&unit| unit == 0).filter(|name| !name.is_empty()).map(String::from_utf16_lossy).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_language_whatever_the_region() {
        for (name, expected) in [
            ("zh-TW", Some(0)),
            ("zh-Hant-HK", Some(0)),
            ("zh-CN", Some(1)),
            ("zh-Hans-SG", Some(1)),
            ("en-GB", Some(2)),
            ("ja-JP", Some(3)),
            ("de-DE", None),
        ] {
            assert_eq!(index(name), expected, "{name}");
        }
        assert_eq!(COPY.0[ENGLISH], "Copy");
        assert_eq!(Text::by_key("action.copy"), Some(COPY));
        assert_eq!(COLOR_COPIED.with("#FFFFFF"), "Copied #FFFFFF");
        assert_eq!(COPY.with("nothing"), "Copy");
        let both = TRANSLATE_WAITING.with_all(&["%d", "5"]);
        assert!(both.contains("%d") && both.contains('5') && !both.contains("%@"), "{both}");
    }
}
