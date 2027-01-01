//! Finds out everything about the texts of a picture that can be known without a translation.

mod icon;
mod language;
mod mark;
mod piece;
mod program;
mod row;
mod shortcut;

use screenshot_reading::{Area, Reading, SecretKind};
use screenshot_translate::is_same;
use screenshot_translation::{Glossary, PageBlock, TranslationPage};

use self::language::{Amounts, LanguageFinder, most, weight};
use self::piece::{Piece, PieceCutter};
use crate::checked::{MOST_BLOCKS, MOST_LETTERS};
use crate::wording::{GlossaryWords, Passage, terms};

/// With less than this part of its letters left to translate, a page is in the wanted language already.
const LEAST_SHARE: f64 = 0.15;

/// What the user wants.
pub struct PageMaker<'a> {
    pub target: &'a str,
    /// For a page that is in the wanted language already.
    pub second: &'a str,
    /// When the user knows better.
    pub source: Option<&'a str>,
    pub glossary: &'a Glossary,
}

impl PageMaker<'_> {
    /// Everything beyond what may come back later stays as it is.
    pub fn page(&self, reading: &Reading) -> TranslationPage {
        let arranged = reading.blocks();
        let cutter = PieceCutter::new(&reading.lines, &arranged);
        let mut pieces: Vec<Piece> = arranged.iter().flat_map(|block| cutter.pieces(block)).collect();
        let kept = [shortcut::shortcuts(&pieces), icon::icons(&pieces, &reading.lines)].concat();
        kept.into_iter().for_each(|index| pieces[index].is_kept = true);

        let whole = Area { x: 0.0, y: 0.0, width: reading.width as f32, height: reading.height as f32 };
        let (mut blocks, mut letters) = (Vec::new(), 0);
        for Piece { kind, text, area, lines, is_kept, mark } in pieces {
            letters += text.chars().count();
            if blocks.len() == MOST_BLOCKS || letters > MOST_LETTERS {
                break;
            }
            let Some(area) = area.shared_with(whole) else { continue };
            let lines = lines.into_iter().filter_map(|line| line.shared_with(whole)).collect();
            let mark = mark.and_then(|mark| mark.shared_with(whole));
            let id = blocks.len() as u32 + 1;
            blocks.push(PageBlock { id, kind, text, area, lines, language: None, is_kept, mark });
        }

        let (mut secrets, mut contacts) = (Vec::new(), Vec::new());
        for secret in reading.secrets() {
            match secret.kind {
                // Nobody else may see these unless the user agrees.
                SecretKind::Card | SecretKind::Key => secrets.push(secret.areas),
                SecretKind::Email | SecretKind::Phone => contacts.extend(secret.areas),
            }
        }
        self.sorted(blocks, secrets, contacts)
    }

    /// The same page once more, because the user wants to read it in another language or has changed the glossary.
    pub fn again(&self, page: &TranslationPage) -> TranslationPage {
        let words = GlossaryWords::new(self.glossary);
        let block = |block: &PageBlock| {
            // Code was found out with the lines around it. A single word may have got a translation since then.
            let is_kept = block.is_kept && block.language.is_none() && !words.are_everything(&block.text);
            PageBlock { is_kept, ..block.clone() }
        };
        self.sorted(page.blocks.iter().map(block).collect(), page.secrets.clone(), page.contacts.clone())
    }

    /// Decides what is translated, and into which language. The blocks that are kept already have nothing in them to
    /// translate. They have no language.
    fn sorted(&self, mut blocks: Vec<PageBlock>, secrets: Vec<Vec<Area>>, contacts: Vec<Area>) -> TranslationPage {
        let passages = Passage::all(&blocks, &terms(self.glossary));
        // What the markers stand for says nothing about the language.
        let open = |(block, passage): (&PageBlock, &Option<Passage>)| {
            passage.as_ref().filter(|_| !block.is_kept).map(Passage::open)
        };
        let texts: Vec<Option<String>> = blocks.iter().zip(&passages).map(open).collect();
        let finder = LanguageFinder::new(&texts.iter().flatten().map(String::as_str).collect::<Vec<_>>(), self.source);
        for (block, text) in blocks.iter_mut().zip(&texts) {
            block.language = text.as_deref().and_then(|text| finder.language(text));
        }

        let weights: Vec<usize> = texts.iter().map(|text| text.as_deref().map_or(0, weight)).collect();
        let is_in =
            |block: &PageBlock, language: &str| block.language.as_deref().is_some_and(|own| is_same(own, language));
        let others = blocks.iter().zip(&weights).filter(|(block, _)| !is_in(block, self.target));
        let left: usize = others.map(|(_, weight)| weight).sum();
        let is_there = (left as f64) < LEAST_SHARE * weights.iter().sum::<usize>() as f64;
        let goal = if is_there && !is_same(self.target, self.second) { self.second } else { self.target };
        let mut amounts = Amounts::new();
        for ((block, text), weight) in blocks.iter_mut().zip(&texts).zip(weights) {
            block.is_kept = text.is_none() || is_in(block, goal);
            if let Some(language) = block.language.clone().filter(|_| !block.is_kept) {
                *amounts.entry(language).or_default() += weight;
            }
        }
        // What people read as "from English to Chinese" is about the text that changes.
        let source = most(&amounts).or(finder.main()).map(str::to_owned);
        TranslationPage { blocks, source, target: goal.to_owned(), secrets, contacts }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{area, block, glossary, line, reading};

    fn maker<'a>(target: &'a str, second: &'a str, glossary: &'a Glossary) -> PageMaker<'a> {
        PageMaker { target, second, source: None, glossary }
    }

    /// Nobody knows anything about these texts yet.
    fn page(texts: &[&str]) -> TranslationPage {
        let block = |(id, text): (u32, &&str)| PageBlock { language: None, ..block(id, text, "") };
        TranslationPage { blocks: (1..).zip(texts).map(block).collect(), ..TranslationPage::default() }
    }

    fn kept(page: &TranslationPage) -> Vec<bool> {
        page.blocks.iter().map(|block| block.is_kept).collect()
    }

    fn languages(page: &TranslationPage) -> Vec<Option<&str>> {
        page.blocks.iter().map(|block| block.language.as_deref()).collect()
    }

    const QUESTION: &str = "Are you sure you want to delete this file?";

    #[test]
    fn keeps_what_has_nothing_to_translate() {
        let none = Glossary::default();
        let texts = page(&[QUESTION, "https://example.com", "1,234", "Export", "開啟檔案"]);
        let page = maker("zh-Hant", "en", &none).again(&texts);
        assert_eq!(kept(&page), [false, true, true, false, true]);
        assert_eq!(languages(&page), [Some("en"), None, None, Some("en"), Some("zh-Hant")]);
        assert_eq!((page.source.as_deref(), page.target.as_str()), (Some("en"), "zh-Hant"));
    }

    #[test]
    fn a_page_in_the_wanted_language_goes_into_the_second() {
        let none = Glossary::default();
        let texts =
            page(&["螢幕截圖會留在這台電腦上，不會傳送到任何地方", "也不需要註冊帳號，選好範圍之後按一下就好", "OK"]);
        let english = maker("zh-Hant", "en", &none).again(&texts);
        assert_eq!((english.target.as_str(), english.source.as_deref()), ("en", Some("zh-Hant")));
        assert_eq!(kept(&english), [false, false, true]);
        // Whoever has chosen the language of the page means the rest of it.
        let same = maker("zh-Hant", "zh-Hant", &none).again(&texts);
        assert_eq!((same.target.as_str(), kept(&same)), ("zh-Hant", vec![true, true, false]));
    }

    #[test]
    fn a_page_can_be_translated_again() {
        let none = Glossary::default();
        let first = maker("zh-Hant", "en", &none).again(&page(&["Aurora", QUESTION]));
        let fixed = glossary(&[("Aurora", None)]);
        let without = maker("zh-Hant", "en", &fixed).again(&first);
        assert_eq!((kept(&without), without.blocks[0].language.as_deref()), (vec![true, false], None));
        let changed = glossary(&[("Aurora", Some("極光"))]);
        assert_eq!(kept(&maker("zh-Hant", "en", &changed).again(&without)), [false, false]);
        let japanese = maker("ja", "en", &none).again(&first);
        assert_eq!((japanese.target.as_str(), kept(&japanese)), ("ja", vec![false, false]));
    }

    /// "return name" and "name = 5" were found to be code by the lines around them. The others were kept because of the
    /// glossary.
    #[test]
    fn code_stays_whatever_words_it_has() {
        let mut first = page(&["return name", "name = 5", "name", "Aurora 2.0", "Aurora!", QUESTION]);
        first.blocks[..5].iter_mut().for_each(|block| block.is_kept = true);
        let words = glossary(&[("name", Some("名稱")), ("Aurora", Some("極光"))]);
        let again = maker("zh-Hant", "en", &words).again(&first);
        assert_eq!(kept(&again), [true, true, false, false, false, false]);
    }

    #[test]
    fn a_picture_becomes_a_page() {
        let card = "4111 1111 1111 1111";
        let found = reading(vec![
            line(QUESTION, 100.0, 100.0),
            line("Write to anna@example.com", 100.0, 300.0),
            line(card, 100.0, 500.0),
            line("• Delete", 100.0, 700.0),
        ]);
        let none = Glossary::default();
        let page = maker("zh-Hant", "en", &none).page(&found);
        assert_eq!(page.blocks.iter().map(|block| block.id).collect::<Vec<_>>(), [1, 2, 3, 4]);
        assert_eq!((kept(&page), page.source.as_deref()), (vec![false, false, true, false], Some("en")));
        assert_eq!((page.blocks[3].text.as_str(), page.blocks[3].lines[0].x), ("Delete", 130.0));
        // Each area reaches a little further than the words.
        let covers = |areas: &[Area], own: Area| areas.len() == 1 && areas[0].shared_with(own) == Some(own);
        assert!(page.secrets.len() == 1 && covers(&page.secrets[0], area(100.0, 500.0, 285.0, 30.0)));
        assert!(covers(&page.contacts, area(235.0, 300.0, 240.0, 30.0)));
        // They are known as long as the page is, also in another language.
        let later = maker("ja", "en", &none).again(&page);
        assert_eq!((later.secrets, later.contacts), (page.secrets, page.contacts));
    }

    #[test]
    fn nothing_is_outside_of_the_picture() {
        let found = reading(vec![line("Are you sure you want to go", 1900.0, 1190.0)]);
        let page = maker("zh-Hant", "en", &Glossary::default()).page(&found);
        let whole = area(0.0, 0.0, 2000.0, 1200.0);
        assert!(page.blocks.iter().all(|block| block.area.shared_with(whole) == Some(block.area)));
        assert_eq!(page.blocks.len(), 1);
        assert!(maker("ja", "en", &Glossary::default()).page(&reading(Vec::new())).blocks.is_empty());
    }
}
