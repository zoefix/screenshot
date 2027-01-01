//! The languages to choose from, with those on top that the user has chosen before.

use screenshot_translate::{Language, is_same, languages};

/// How many of them are on top.
const MOST: usize = 4;

/// What the settings keep: a language on each line, the last one first. Only what is still on offer counts.
fn stored(text: &str) -> impl Iterator<Item = String> {
    let known = languages();
    text.lines().filter_map(move |tag| known.iter().find(|language| language.tag == tag).map(|known| known.tag.clone()))
}

/// Puts a language on top for the next time.
pub fn remember(text: &str, tag: &str) -> String {
    let others = stored(text).filter(|other| !is_same(other, tag));
    [tag.to_owned()].into_iter().chain(others).take(MOST).collect::<Vec<_>>().join("\n")
}

/// Those that were chosen last, with the two from the settings as long as there are not enough of them, and then all
/// others.
pub fn offer(text: &str, first: &str, second: &str) -> (Vec<Language>, Vec<Language>) {
    let mut recent: Vec<String> = Vec::new();
    for tag in stored(text).chain([first.to_owned(), second.to_owned()]) {
        if recent.len() < MOST && !recent.iter().any(|other| is_same(other, &tag)) {
            recent.push(tag);
        }
    }
    let all = languages();
    let on_top = recent.iter().filter_map(|tag| all.iter().find(|known| is_same(&known.tag, tag)).cloned()).collect();
    let others = all.into_iter().filter(|known| !recent.iter().any(|tag| is_same(tag, &known.tag))).collect();
    (on_top, others)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tags(languages: &[Language]) -> Vec<&str> {
        languages.iter().map(|language| language.tag.as_str()).collect()
    }

    #[test]
    fn what_was_chosen_last_is_on_top() {
        let mut text = String::new();
        for tag in ["ja", "ko", "xx-nothing", "fr", "de", "ja", "es"] {
            text = remember(&text, tag);
        }
        let (recent, others) = offer(&text, "zh-Hant", "en");
        assert_eq!(tags(&recent), ["es", "ja", "de", "fr"]);
        assert!(tags(&others).contains(&"ko") && !tags(&others).contains(&"ja"));
    }

    #[test]
    fn the_languages_of_the_settings_are_there_from_the_beginning() {
        let (recent, others) = offer("", "zh-Hant", "ja");
        assert_eq!(tags(&recent), ["zh-Hant", "ja"]);
        assert_eq!(recent.len() + others.len(), languages().len());
        // Nobody offers the same one twice.
        assert_eq!(tags(&offer("ja\nnonsense", "ja", "ja").0), ["ja"]);
    }
}
