//! The text of a block the way a model gets it, with markers such as ⟦1⟧ in place of what has to stay.

use std::ops::Range;

use screenshot_reading::BlockKind;
use screenshot_translate::{Block, Kind, Prepared, Term, prepare, restore};
use screenshot_translation::PageBlock;

use super::glossary::GlossaryWords;
use super::punctuation::tidied;

#[derive(Clone, PartialEq, Eq)]
#[cfg_attr(test, derive(Debug))]
pub struct Passage {
    pub id: u32,
    pub kind: Kind,
    pub marked: String,
    /// What the markers stand for, in their order.
    kept: Vec<String>,
}

impl Passage {
    /// One for each block, and None where there is nothing to translate. `terms` without a translation stay as they
    /// are.
    pub fn all<'a>(blocks: impl IntoIterator<Item = &'a PageBlock>, terms: &[Term]) -> Vec<Option<Self>> {
        let text =
            |block: &PageBlock| Block { id: block.id, kind: kind(block.kind), text: block.text.clone(), max_chars: 0 };
        let texts: Vec<Block> = blocks.into_iter().map(text).collect();
        let passage = |(block, prepared): (&Block, Prepared)| match prepared {
            Prepared::Text { text, kept } => Some(Self { id: block.id, kind: block.kind, marked: text, kept }),
            Prepared::Nothing => None,
        };
        texts.iter().zip(prepare(&texts, terms)).map(passage).collect()
    }

    /// The text without what has to stay.
    pub fn open(&self) -> String {
        (1..=self.kept.len()).fold(self.marked.clone(), |text, number| text.replace(&marker(number), " "))
    }

    /// What to write in place of the original. None when one of the markers got lost in the translation.
    pub fn restored(&self, translation: &str, language: &str) -> Option<String> {
        filled(restore(&tidied(translation, language), &self.kept))
    }

    /// The same for a text that nobody has to tidy up, with the words of the user for what the markers stand for.
    pub fn completed(&self, text: &str, words: &GlossaryWords<'_>) -> Option<String> {
        let kept: Vec<String> = self.kept.iter().map(|part| words.translated_in_kept(part)).collect();
        filled(restore(text, &kept))
    }
}

fn filled(text: Option<String>) -> Option<String> {
    text.filter(|text| !text.trim().is_empty())
}

fn marker(number: usize) -> String {
    format!("⟦{number}⟧")
}

fn kind(kind: BlockKind) -> Kind {
    match kind {
        BlockKind::Paragraph => Kind::Paragraph,
        BlockKind::Heading => Kind::Heading,
        BlockKind::ListItem => Kind::ListItem,
        BlockKind::TableCell => Kind::TableCell,
        BlockKind::Button => Kind::Button,
    }
}

/// Which parts of a text are left to a translation, in bytes. Everything else is code, an address or a number.
pub fn open_ranges(text: &str) -> Vec<Range<usize>> {
    let block = Block { id: 0, kind: Kind::Paragraph, text: text.to_owned(), max_chars: 0 };
    let Some(Prepared::Text { text: prepared, kept }) = prepare(&[block], &[]).pop() else { return Vec::new() };
    let (mut ranges, mut place, mut rest) = (Vec::new(), 0, prepared.as_str());
    for (number, part) in (1..).zip(&kept) {
        let Some((open, behind)) = rest.split_once(&marker(number)) else { break };
        ranges.push(place..place + open.len());
        place += open.len() + part.len();
        rest = behind;
    }
    ranges.push(place..place + rest.len());
    ranges.retain(|range| !range.is_empty());
    ranges
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::block;

    fn made(text: &str) -> Passage {
        Passage::all([&block(1, text, "en")], &[]).remove(0).unwrap()
    }

    #[test]
    fn what_has_to_stay_comes_back() {
        let passage = made("Press ⌘C to open README.md");
        assert_eq!((passage.marked.as_str(), passage.kept.len()), ("Press ⟦1⟧ to open ⟦2⟧", 2));
        assert_eq!(passage.open(), "Press   to open  ");
        let restored = |translation: &str| passage.restored(translation, "zh-Hant");
        assert_eq!(restored("按 ⟦1⟧ 開啟 ⟦2⟧.").as_deref(), Some("按⌘C開啟README.md。"));
        assert_eq!(restored(" ⟦1⟧⟦2⟧ ").as_deref(), Some("⌘CREADME.md"));
        assert_eq!(restored("按 ⟦1⟧ 開啟"), None);
        assert_eq!(made("Save").restored(" ", "en"), None);
    }

    #[test]
    fn a_block_without_words_has_none() {
        let blocks = [block(1, "https://example.com", "en"), block(2, "1,234", "en"), block(3, "Save", "en")];
        let ids: Vec<Option<u32>> =
            Passage::all(&blocks, &[]).iter().map(|found| found.as_ref().map(|one| one.id)).collect();
        assert_eq!(ids, [None, None, Some(3)]);
    }

    #[test]
    fn knows_what_is_left_to_translate() {
        let open = |text: &'static str| open_ranges(text).into_iter().map(|range| &text[range]).collect::<Vec<_>>();
        assert_eq!(open("Open README.md in 2026年"), ["Open ", " in ", "年"]);
        assert_eq!(open("Save all"), ["Save all"]);
        assert!(open("https://example.com").is_empty() && open("").is_empty());
    }
}
