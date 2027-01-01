//! What this computer translates by itself: one way of writing Chinese into the other, and words for which the user has
//! given a translation. Everything else takes somebody who is asked.

use screenshot_translate::{is_same, to_simplified, to_traditional};
use screenshot_translation::{Origin, PageBlock};

use super::punctuation::quoted;
use super::{GlossaryWords, Passage, Wording};

/// The translations of those blocks that need nobody else.
pub fn translations(blocks: &[&PageBlock], target: &str, words: &GlossaryWords<'_>) -> Vec<Wording> {
    let wording = |(block, passage): (&&PageBlock, Option<Passage>)| {
        let text = match passage {
            // There are only words in it that the user has chosen.
            None => words.translated_in_kept(&block.text),
            Some(passage) => {
                let text = converted(&passage.marked, block.language.as_deref()?, target)?;
                passage.completed(&text, words)?
            }
        };
        Some(Wording { id: block.id, text, origin: Origin::Dictionary })
    };
    let passages = Passage::all(blocks.iter().copied(), &words.kept());
    blocks.iter().zip(passages).filter_map(wording).collect()
}

fn converted(text: &str, source: &str, target: &str) -> Option<String> {
    let is_chinese = |language: &str| is_same(language, "zh-Hant") || is_same(language, "zh-Hans");
    if !is_chinese(source) || !is_chinese(target) || is_same(source, target) {
        return None;
    }
    let is_traditional = is_same(target, "zh-Hant");
    Some(if is_traditional { quoted(&to_traditional(text), target) } else { to_simplified(text) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{block, glossary};

    fn translated(blocks: &[PageBlock], target: &str, entries: &[(&str, Option<&str>)]) -> Vec<(u32, String)> {
        let glossary = glossary(entries);
        let blocks: Vec<&PageBlock> = blocks.iter().collect();
        let found = translations(&blocks, target, &GlossaryWords::new(&glossary));
        found.into_iter().map(|wording| (wording.id, wording.text)).collect()
    }

    #[test]
    fn a_dictionary_knows_both_ways_of_writing_chinese() {
        let blocks = [block(1, "打开“软件”设置 https://example.com", "zh-Hans"), block(2, "Save", "en")];
        let expected = [(1, "開啟「軟體」設定 https://example.com".to_owned())];
        assert_eq!(translated(&blocks, "zh-Hant", &[]), expected);
        assert_eq!(translated(&[block(1, "開啟軟體設定", "zh-Hant")], "zh-CN", &[]), [(1, "打开软件设置".to_owned())]);
        assert!(translated(&[block(1, "開啟軟體設定", "zh-Hant")], "zh-TW", &[]).is_empty());
        assert!(translated(&[block(1, "開啟軟體設定", "zh-Hant")], "ja", &[]).is_empty());
    }

    #[test]
    fn nobody_has_to_be_asked_about_the_words_of_the_user() {
        let blocks = [block(1, "Aurora 2.0", "en"), block(2, "Aurora is here", "en")];
        assert_eq!(translated(&blocks, "zh-Hant", &[("Aurora", Some("極光"))]), [(1, "極光 2.0".to_owned())]);
        // They count in Chinese as well.
        let text = [block(1, "打开 Aurora", "zh-Hans")];
        assert_eq!(translated(&text, "zh-Hant", &[("Aurora", Some("極光"))]), [(1, "開啟 極光".to_owned())]);
    }
}
