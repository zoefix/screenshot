//! Finds out what language the texts on a page are in. "Share" alone could be anything, so all of them have a say in
//! it.

use std::collections::BTreeMap;

use screenshot_reading::is_dense;
use screenshot_translate::main_language;

use crate::letters::{count, is_latin};

/// Up to this length Japanese is often written without any letter of its own.
const SHORTEST: usize = 12;

/// How much text there is in each language.
pub type Amounts = BTreeMap<String, usize>;

pub struct LanguageFinder {
    /// The language of most of the text. None when nobody can tell.
    main: Option<String>,
    /// Among the texts that leave no doubt.
    known: Amounts,
    /// The user knows better.
    chosen: Option<String>,
}

#[derive(PartialEq, Eq)]
enum Script {
    Latin,
    Dense,
    Other,
}

impl LanguageFinder {
    pub fn new(texts: &[&str], chosen: Option<&str>) -> Self {
        let (mut known, mut doubtful) = (Amounts::new(), Amounts::new());
        for text in texts {
            let Some(language) = main_language(text) else { continue };
            let amounts = if may_be_japanese(text, &language) { &mut doubtful } else { &mut known };
            *amounts.entry(language).or_default() += weight(text);
        }
        let japanese = known.get("ja").copied().unwrap_or(0);
        let chinese: usize = known.iter().filter(|(tag, _)| tag.starts_with("zh")).map(|(_, weight)| weight).sum();
        let is_japanese = japanese > chinese && 6 * japanese >= doubtful.values().sum::<usize>();
        for (language, weight) in doubtful {
            *known.entry(if is_japanese { "ja".into() } else { language }).or_default() += weight;
        }
        // Without any character that differs, Chinese is written like the rest of the page.
        if let Some(either) = known.remove("zh") {
            let way = way_of_chinese(&known);
            *known.entry(way.into()).or_default() += either;
        }
        let chosen = chosen.map(str::to_owned);
        // Single labels may say too little where all of them together do not.
        let main =
            chosen.clone().or_else(|| most(&known).map(str::to_owned)).or_else(|| main_language(&texts.join(" ")));
        Self { main, known, chosen }
    }

    pub fn main(&self) -> Option<&str> {
        self.main.as_deref()
    }

    pub fn language(&self, text: &str) -> Option<String> {
        if let Some(chosen) = self.chosen.as_deref().filter(|chosen| can_be_written(text, chosen)) {
            return Some(chosen.to_owned());
        }
        let Some(language) = main_language(text) else { return self.likely(text).map(str::to_owned) };
        if self.main() == Some("ja") && may_be_japanese(text, &language) {
            return Some("ja".to_owned());
        }
        Some(if language == "zh" { way_of_chinese(&self.known).to_owned() } else { language })
    }

    /// For a text that says too little by itself. What is on the rest of the page counts more than any guess about
    /// three words. Where nobody knows the page either, whoever translates will find out.
    fn likely(&self, text: &str) -> Option<&str> {
        let main = self.main()?;
        // On a page in another script, Latin letters are mostly English.
        [main, "en"].into_iter().find(|language| can_be_written(text, language))
    }
}

/// The one with the most text.
pub fn most(amounts: &Amounts) -> Option<&str> {
    amounts.iter().rev().max_by_key(|(_, weight)| **weight).map(|(language, _)| language.as_str())
}

/// Letters of Chinese, Japanese and Korean say more than others.
pub fn weight(text: &str) -> usize {
    let weight = |letter: char| if is_dense(letter) { 3 } else { usize::from(letter.is_alphabetic()) };
    text.chars().map(weight).sum()
}

fn may_be_japanese(text: &str, language: &str) -> bool {
    language.starts_with("zh") && count(text, is_dense) <= SHORTEST
}

/// The way in which Chinese is written on the page.
fn way_of_chinese(known: &Amounts) -> &'static str {
    if known.get("zh-Hans") > known.get("zh-Hant") { "zh-Hans" } else { "zh-Hant" }
}

/// Whether the letters of a text are those that a language is written with.
fn can_be_written(text: &str, language: &str) -> bool {
    let (dense, latin) = (count(text, is_dense), count(text, is_latin));
    match script(language) {
        Script::Dense => dense > 0,
        Script::Latin => latin > 0 && latin >= dense,
        Script::Other => count(text, char::is_alphabetic) > dense + latin,
    }
}

fn script(language: &str) -> Script {
    match language.split(['-', '_']).next().unwrap_or_default() {
        "zh" | "yue" | "ja" | "ko" => Script::Dense,
        "ar" | "bg" | "bn" | "el" | "fa" | "he" | "hi" | "ru" | "sr" | "th" | "uk" | "ur" => Script::Other,
        _ => Script::Latin,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finder(texts: &[&str]) -> LanguageFinder {
        LanguageFinder::new(texts, None)
    }

    #[test]
    fn a_short_text_goes_by_the_page() {
        let german = finder(&["Möchten Sie die Änderungen speichern? Die Datei wird nicht gelöscht.", "Export"]);
        assert_eq!((german.main(), german.language("Export").as_deref()), (Some("de"), Some("de")));
        let english = finder(&["Are you sure you want to delete this file?", "Export"]);
        assert_eq!((english.main(), english.language("Export").as_deref()), (Some("en"), Some("en")));
    }

    #[test]
    fn all_labels_together_may_be_enough() {
        let labels = finder(&["Öffnen mit", "Sichern unter", "Ablage und mehr", "Suchen in"]);
        assert_eq!((labels.main(), labels.language("Sichern unter").as_deref()), (Some("de"), Some("de")));
    }

    #[test]
    fn japanese_has_words_without_any_letter_of_its_own() {
        let page = finder(&["設定を開くとすべての項目が表示されます", "設定", "検索", "保存"]);
        assert_eq!(page.main(), Some("ja"));
        for (text, language) in [("設定", "ja"), ("検索", "ja"), ("Finder", "en"), ("설정을 엽니다", "ko")] {
            assert_eq!(page.language(text).as_deref(), Some(language), "{text}");
        }
    }

    #[test]
    fn chinese_is_written_in_one_way_on_a_page() {
        let page = finder(&["请在设置里选择要保存的文件夹位置", "信息", "中文"]);
        assert_eq!((page.main(), page.language("信息").as_deref()), (Some("zh-Hans"), Some("zh-Hans")));
        assert_eq!(page.language("儲存檔案").as_deref(), Some("zh-Hant"));
        assert_eq!(finder(&["螢幕截圖會留在這台電腦上"]).language("信息").as_deref(), Some("zh-Hant"));
    }

    #[test]
    fn the_user_knows_better() {
        let page = LanguageFinder::new(&["設定", "Open", "42"], Some("ja"));
        assert_eq!((page.main(), page.language("設定").as_deref()), (Some("ja"), Some("ja")));
        assert_eq!(page.language("Open").as_deref(), Some("en"));
    }

    #[test]
    fn nobody_claims_to_know_what_nobody_can_tell() {
        let empty = finder(&[]);
        assert_eq!((empty.main(), empty.language("42"), empty.language("Export")), (None, None, None));
        let english = finder(&["Are you sure you want to delete this file?"]);
        assert_eq!((english.language("42"), english.language("Привет")), (None, Some("ru".to_owned())));
    }
}
