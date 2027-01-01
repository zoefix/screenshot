//! Writes translations into the picture as they come: those that arrive within a moment together, in the order of the
//! page.

use std::collections::{BTreeMap, BTreeSet};
use std::mem;

use screenshot_reading::{Area, Problem, picture_length};
use screenshot_translation::{Answer, Atlas, Draft, LARGEST_PICTURE, LetteredBlock, Origin, Scribe, TranslationPage};

use crate::errand::Errand;
use crate::wording::Wording;

pub struct PageWriter<'a> {
    errand: &'a Errand<'a>,
    scribe: Box<dyn Scribe>,
    originals: BTreeMap<u32, &'a str>,
    /// The blocks whose complete words are in the picture since an earlier job. None when there was none, so that there
    /// are only originals.
    lettered: Option<BTreeSet<u32>>,
    waiting: BTreeMap<u32, Wording>,
    written: BTreeMap<u32, Written>,
    /// Words of a model that do not fit.
    too_long: BTreeMap<u32, Wording>,
}

struct Written {
    text: String,
    is_truncated: bool,
}

/// A text on its way into the picture.
struct Sheet {
    wording: Wording,
    /// None where the original is right after all: it comes back as it was, without a picture over it.
    draft: Option<Draft>,
}

impl Sheet {
    fn is_truncated(&self) -> bool {
        self.draft.as_ref().is_some_and(|draft| draft.is_truncated)
    }

    fn has_place(&self) -> bool {
        self.draft.as_ref().is_some_and(|draft| draft.has_place)
    }
}

impl<'a> PageWriter<'a> {
    pub fn new(
        page: &'a TranslationPage,
        lettered: Option<&[u32]>,
        scribe: Box<dyn Scribe>,
        errand: &'a Errand<'a>,
    ) -> Self {
        Self {
            errand,
            scribe,
            originals: page.blocks.iter().map(|block| (block.id, block.text.as_str())).collect(),
            lettered: lettered.map(|ids| ids.iter().copied().collect()),
            waiting: BTreeMap::new(),
            written: BTreeMap::new(),
            too_long: BTreeMap::new(),
        }
    }

    /// Takes translations at any time. They appear with `flush`.
    pub fn write(&mut self, wordings: Vec<Wording>) {
        self.waiting.extend(wordings.into_iter().map(|wording| (wording.id, wording)));
    }

    /// The blocks for which a model has found words that do not fit.
    pub fn blocks_to_shorten(&self) -> Vec<u32> {
        self.too_long.keys().copied().collect()
    }

    /// Writes everything that is there. When the last word is spoken, that includes what does not fit, unless something
    /// complete is there already.
    pub fn flush(&mut self, is_last: bool) -> Result<(), Problem> {
        let mut wordings = mem::take(&mut self.waiting);
        if is_last {
            for (id, wording) in mem::take(&mut self.too_long) {
                wordings.entry(id).or_insert(wording);
            }
        }
        let news: Vec<Wording> = wordings.into_values().filter(|wording| self.is_new(wording)).collect();
        if news.is_empty() {
            return Ok(());
        }
        self.errand.go_on()?;
        let mut sheets = self.sheets(news);
        // Words that end in the middle are no improvement on others. Maybe the model finds shorter ones.
        for sheet in sheets.iter().filter(|sheet| sheet.wording.origin == Origin::Model) {
            if sheet.is_truncated() {
                self.too_long.insert(sheet.wording.id, sheet.wording.clone());
            } else {
                self.too_long.remove(&sheet.wording.id);
            }
        }
        sheets.retain(|sheet| {
            let id = &sheet.wording.id;
            let is_covered = self.lettered.as_ref().is_some_and(|lettered| lettered.contains(id))
                || self.written.get(id).is_some_and(|written| !written.is_truncated);
            !self.too_long.contains_key(id) || (is_last && !is_covered)
        });
        for sheet in &sheets {
            let written = Written { text: sheet.wording.text.clone(), is_truncated: sheet.is_truncated() };
            self.written.insert(sheet.wording.id, written);
        }
        self.show(&sheets)
    }

    /// A block whose text does not change gets no new picture. After an earlier job nobody here knows what there is in
    /// its place, not even whether that is still the original.
    fn is_new(&self, wording: &Wording) -> bool {
        match self.written.get(&wording.id) {
            Some(written) => written.text != wording.text,
            None => self.lettered.is_some() || !self.is_original(wording),
        }
    }

    fn is_original(&self, wording: &Wording) -> bool {
        self.originals.get(&wording.id).is_some_and(|original| *original == wording.text)
    }

    /// All of them are set at once, because those that belong together get the same size.
    fn sheets(&mut self, wordings: Vec<Wording>) -> Vec<Sheet> {
        let changed = wordings.iter().filter(|wording| !self.is_original(wording));
        let texts: Vec<(u32, &str)> = changed.map(|wording| (wording.id, wording.text.as_str())).collect();
        let drafts = if texts.is_empty() { Vec::new() } else { self.scribe.set(&texts) };
        let mut drafts: BTreeMap<u32, Draft> = drafts.into_iter().map(|draft| (draft.id, draft)).collect();
        wordings.into_iter().map(|wording| Sheet { draft: drafts.remove(&wording.id), wording }).collect()
    }

    fn show(&mut self, sheets: &[Sheet]) -> Result<(), Problem> {
        if sheets.is_empty() {
            return Ok(());
        }
        self.errand.go_on()?;
        let ids: Vec<u32> = sheets.iter().filter(|sheet| sheet.has_place()).map(|sheet| sheet.wording.id).collect();
        let atlases = if ids.is_empty() { Vec::new() } else { self.scribe.draw(&ids) };
        self.errand.go_on()?;
        let texts = sheets.iter().map(|sheet| (&sheet.wording, sheet.is_truncated())).collect();
        for (answer, pixels) in messages(self.errand.id(), texts, atlases) {
            self.errand.show(&answer, &pixels);
        }
        Ok(())
    }
}

/// One for each atlas with the texts that have their pictures in it. Those without a picture come along with the first.
pub fn messages(id: u32, mut texts: Vec<(&Wording, bool)>, atlases: Vec<Atlas>) -> Vec<(Answer, Vec<u8>)> {
    let block = |(wording, is_truncated): (&Wording, bool), area: Area, place: Area| LetteredBlock {
        id: wording.id,
        text: wording.text.clone(),
        area,
        place,
        is_truncated,
        origin: wording.origin,
    };
    let mut messages: Vec<(u32, u32, Vec<LetteredBlock>, Vec<u8>)> = Vec::new();
    for atlas in atlases.into_iter().filter(is_sound) {
        let mut blocks = Vec::new();
        for lettered in &atlas.blocks {
            if let Some(index) = texts.iter().position(|(wording, _)| wording.id == lettered.id) {
                blocks.push(block(texts.remove(index), lettered.area, lettered.place));
            }
        }
        if !blocks.is_empty() {
            messages.push((atlas.width, atlas.height, blocks, atlas.pixels));
        }
    }
    if messages.is_empty() && !texts.is_empty() {
        messages.push((0, 0, Vec::new(), Vec::new()));
    }
    if let Some((_, _, blocks, _)) = messages.first_mut() {
        blocks.extend(texts.into_iter().map(|text| block(text, Area::default(), Area::default())));
    }
    let answer = |(width, height, blocks, pixels)| (Answer::Lettered { id, width, height, blocks }, pixels);
    messages.into_iter().map(answer).collect()
}

/// Whoever gets something else would not listen any more.
fn is_sound(atlas: &Atlas) -> bool {
    let length = picture_length(atlas.width, atlas.height);
    length.is_some_and(|length| length == atlas.pixels.len() && length as u64 <= LARGEST_PICTURE)
}

#[cfg(test)]
mod tests {
    use screenshot_translation::Lettered;

    use super::*;
    use crate::testing::{Notes, Paper, area, block};

    /// What has become of each block: its text, whether it has a picture, and whether it is cut off.
    type Seen = (u32, String, bool, bool);

    /// The second block has room for four letters, and the third one has no place at all.
    fn page() -> TranslationPage {
        let blocks = vec![block(1, "Delete the file", "en"), block(2, "Delete", "en"), block(3, "Slanted", "en")];
        TranslationPage { blocks, ..TranslationPage::default() }
    }

    fn with(lettered: Option<&[u32]>, work: impl FnOnce(&mut PageWriter<'_>)) -> Vec<Vec<Seen>> {
        let (page, notes, paper) = (page(), Notes::default(), Paper::with([(1, 40), (2, 4)]));
        let say = notes.say();
        let errand = Errand::new(7, &say);
        work(&mut PageWriter::new(&page, lettered, paper.scribe(), &errand));
        let seen = |block: LetteredBlock| (block.id, block.text, block.area.width > 0.0, block.is_truncated);
        notes.lettered().into_iter().map(|blocks| blocks.into_iter().map(seen).collect()).collect()
    }

    fn whole(id: u32, text: &str) -> Seen {
        (id, text.to_owned(), true, false)
    }

    fn without_picture(id: u32, text: &str) -> Seen {
        (id, text.to_owned(), false, false)
    }

    fn cut_off(id: u32, text: &str) -> Seen {
        (id, text.to_owned(), true, true)
    }

    fn words(texts: &[(u32, &str)]) -> Vec<Wording> {
        let wording = |(id, text): &(u32, &str)| Wording { id: *id, text: (*text).into(), origin: Origin::Model };
        texts.iter().map(wording).collect()
    }

    const ORIGINAL: &str = "Delete the file";
    const LONG: &str = "永遠刪除這個檔案";

    #[test]
    fn what_comes_together_is_written_together() {
        let seen = with(None, |writer| {
            writer.write(words(&[(3, "傾斜"), (1, "刪除檔案")]));
            writer.write(words(&[(1, "刪掉檔案")]));
            writer.flush(false).unwrap();
            // Nothing is new.
            writer.write(words(&[(1, "刪掉檔案"), (2, "Delete")]));
            writer.flush(false).unwrap();
            writer.write(words(&[(1, "移除檔案")]));
            writer.flush(true).unwrap();
        });
        let first = vec![whole(1, "刪掉檔案"), without_picture(3, "傾斜")];
        assert_eq!(seen, [first, vec![whole(1, "移除檔案")]]);
    }

    #[test]
    fn words_that_do_not_fit_wait_for_shorter_ones() {
        let seen = with(None, |writer| {
            writer.write(words(&[(1, "刪除檔案"), (2, LONG)]));
            writer.flush(false).unwrap();
            assert_eq!(writer.blocks_to_shorten(), [2]);
            writer.write(words(&[(2, "刪除")]));
            writer.flush(false).unwrap();
            assert!(writer.blocks_to_shorten().is_empty());
            writer.flush(true).unwrap();
        });
        assert_eq!(seen, [vec![whole(1, "刪除檔案")], vec![whole(2, "刪除")]]);
        // Without any they are cut off.
        let seen = with(None, |writer| {
            writer.write(words(&[(2, LONG)]));
            writer.flush(false).unwrap();
            writer.flush(true).unwrap();
        });
        assert_eq!(seen, [vec![cut_off(2, LONG)]]);
    }

    /// What an earlier job has put into the picture is only known to the app.
    #[test]
    fn only_better_words_replace_those_of_an_earlier_job() {
        let seen = |lettered: &[u32]| {
            with(Some(lettered), |writer| {
                writer.write(words(&[(1, ORIGINAL), (2, LONG)]));
                writer.flush(false).unwrap();
                writer.flush(true).unwrap();
            })
        };
        // The first text is to be seen again. For the second one, words that are cut off are only better than none.
        assert_eq!(seen(&[1, 2]), [vec![without_picture(1, ORIGINAL)]]);
        assert_eq!(seen(&[]), [vec![without_picture(1, ORIGINAL)], vec![cut_off(2, LONG)]]);
    }

    #[test]
    fn a_text_that_stays_as_it_is_needs_no_picture() {
        let seen = with(None, |writer| {
            writer.write(words(&[(1, ORIGINAL)]));
            writer.flush(true).unwrap();
        });
        assert!(seen.is_empty());
        let seen = with(None, |writer| {
            writer.write(words(&[(1, "刪除檔案")]));
            writer.flush(false).unwrap();
            writer.write(words(&[(1, ORIGINAL)]));
            writer.flush(true).unwrap();
        });
        assert_eq!(seen, [vec![whole(1, "刪除檔案")], vec![without_picture(1, ORIGINAL)]]);
    }

    #[test]
    fn nothing_strange_goes_out() {
        let text = Wording { id: 1, text: "好".into(), origin: Origin::Model };
        let place = area(0.0, 0.0, 2.0, 1.0);
        let atlas = |pixels: usize| Atlas {
            width: 2,
            height: 1,
            pixels: vec![0; pixels],
            blocks: vec![Lettered { id: 1, area: place, place }, Lettered { id: 9, area: place, place }],
        };
        let sizes = |atlases: Vec<Atlas>| {
            let messages = messages(7, vec![(&text, false)], atlases).into_iter();
            let size = |(answer, pixels): (Answer, Vec<u8>)| match answer {
                Answer::Lettered { id: 7, width, height, blocks } => (width, height, blocks.len(), pixels.len()),
                other => panic!("{other:?}"),
            };
            messages.map(size).collect::<Vec<_>>()
        };
        assert_eq!(sizes(vec![atlas(8)]), [(2, 1, 1, 8)]);
        assert_eq!(sizes(vec![atlas(7)]), [(0, 0, 1, 0)]);
        assert_eq!(sizes(Vec::new()), [(0, 0, 1, 0)]);
    }
}
