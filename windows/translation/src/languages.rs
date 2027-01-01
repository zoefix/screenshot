//! The languages to translate into.

use screenshot_settings::{Settings, key};
use screenshot_translate::{is_same, languages};

/// The name of a language in itself, such as 日本語.
pub fn name_of(tag: &str) -> String {
    let name = |tag: String| languages().into_iter().find(|language| language.tag == tag).map(|language| language.name);
    offered(tag).and_then(name).unwrap_or_else(|| tag.to_owned())
}

/// What the user wants to read: what they have chosen, or the language of the app. BCP 47.
pub fn target_language(settings: &Settings, app: &str) -> String {
    offered(&settings.get(&key::TRANSLATE_TARGET)).or_else(|| offered(app)).unwrap_or_else(|| "en".into())
}

/// For text that is in that language already. English, unless that is the first one. `preferred` are the languages of the user, the
/// most important one first.
pub fn second_language(settings: &Settings, app: &str, preferred: &[String]) -> String {
    let target = target_language(settings, app);
    let other = |tag: &str| offered(tag).filter(|tag| !is_same(tag, &target));
    if let Some(chosen) = other(&settings.get(&key::TRANSLATE_SECOND)) {
        return chosen;
    }
    if !is_same(&target, "en") {
        return "en".into();
    }
    preferred.iter().find_map(|tag| other(tag)).unwrap_or_else(|| "ja".into())
}

/// The tag of the same language on the list, if it is there.
fn offered(tag: &str) -> Option<String> {
    if tag.is_empty() {
        return None;
    }
    let tags = || languages().into_iter().map(|language| language.tag);
    // Portuguese is there twice, for example.
    tags().find(|known| known.eq_ignore_ascii_case(tag)).or_else(|| tags().find(|known| is_same(known, tag)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_is_always_a_language() {
        let mut settings = Settings::default();
        assert_eq!(target_language(&settings, "zh-TW"), "zh-Hant");
        assert_eq!(second_language(&settings, "zh-TW", &[]), "en");
        assert_eq!(second_language(&settings, "en-US", &["en-US".into(), "fr-FR".into()]), "fr");
        assert_eq!(second_language(&settings, "en-US", &[]), "ja");
        settings.set(&key::TRANSLATE_TARGET, "ja".into());
        settings.set(&key::TRANSLATE_SECOND, "ja".into());
        assert_eq!(
            (target_language(&settings, "en"), second_language(&settings, "en", &[])),
            ("ja".into(), "en".into())
        );
        assert_eq!(name_of("zh-TW"), "繁體中文");
        for language in languages() {
            settings.set(&key::TRANSLATE_TARGET, language.tag.clone());
            assert_eq!((target_language(&settings, "en"), name_of(&language.tag)), (language.tag, language.name));
        }
    }
}
