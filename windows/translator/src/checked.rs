//! A look at what another process wants to have translated or written, at every value that could do harm.

use std::collections::HashSet;

use screenshot_reading::{Area, Picture, Problem};
use screenshot_translation::{LetterJob, ModelAccess, TranslateJob, TranslationPage};

pub const MOST_BLOCKS: usize = 5_000;
pub const MOST_LETTERS: usize = 200_000;
/// A line has a few letters at least.
const MOST_BOXES: usize = 100_000;
/// Of an address, a key or the name of a model, in bytes. What the user adds to requests may be longer.
const LONGEST_SETTING: usize = 4_096;
const LONGEST_EXTRAS: usize = 8_192;
/// The longest language tag that BCP 47 tells programs to expect.
const LONGEST_LANGUAGE: usize = 35;

pub fn translation(job: &TranslateJob, picture: &Picture) -> Result<(), Problem> {
    let mut languages = [&job.target, &job.second].into_iter().chain(&job.source);
    let are_few = [&job.finished].into_iter().chain(&job.lettered).all(|ids| ids.len() <= MOST_BLOCKS);
    let is_fine = languages.all(|tag| is_language(tag))
        && are_few
        && job.model.as_ref().is_none_or(is_access)
        && job.page.as_ref().is_none_or(|page| is_page(page, picture));
    if is_fine { Ok(()) } else { Err(Problem::Failed) }
}

pub fn letters(job: &LetterJob, picture: &Picture) -> Result<(), Problem> {
    let length: usize = job.texts.values().map(|text| text.chars().count()).sum();
    let is_fine = job.texts.len() <= MOST_BLOCKS && length <= MOST_LETTERS && is_page(&job.page, picture);
    if is_fine { Ok(()) } else { Err(Problem::Failed) }
}

pub fn is_access(access: &ModelAccess) -> bool {
    let settings = [&access.service, &access.endpoint, &access.model.id, &access.key];
    settings.iter().all(|text| text.len() <= LONGEST_SETTING) && access.options.extras.len() <= LONGEST_EXTRAS
}

fn is_language(tag: &str) -> bool {
    let is_part = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_');
    (1..=LONGEST_LANGUAGE).contains(&tag.len()) && tag.bytes().all(is_part)
}

/// Whether everything is where the picture is, and not more than there can be.
fn is_page(page: &TranslationPage, picture: &Picture) -> bool {
    let (width, height) = (picture.width() as f32, picture.height() as f32);
    // Reading rounds, too. None of these is true for something that is no number.
    let is_inside = |area: &Area| {
        area.x >= -1.0
            && area.y >= -1.0
            && area.width >= 0.0
            && area.height >= 0.0
            && area.right() <= width + 1.0
            && area.bottom() <= height + 1.0
    };
    let areas = page.blocks.iter().flat_map(|block| [&block.area].into_iter().chain(&block.lines).chain(&block.mark));
    let areas = areas.chain(page.secrets.iter().flatten()).chain(&page.contacts);
    let mut languages = page.blocks.iter().filter_map(|block| block.language.as_ref()).chain(&page.source);
    let ids: HashSet<u32> = page.blocks.iter().map(|block| block.id).collect();
    page.blocks.len() <= MOST_BLOCKS
        && ids.len() == page.blocks.len()
        && page.blocks.iter().map(|block| block.text.chars().count()).sum::<usize>() <= MOST_LETTERS
        && areas.clone().count() <= MOST_BOXES
        && areas.clone().all(is_inside)
        && is_language(&page.target)
        && languages.all(|tag| is_language(tag))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{access, area, block, job, picture};

    const WHOLE: Area = Area { x: 0.0, y: 0.0, width: 64.0, height: 40.0 };

    fn page(own: Area, count: usize) -> TranslationPage {
        let blocks = (1..=count as u32).map(|id| screenshot_translation::PageBlock {
            area: own,
            lines: vec![own],
            ..block(id, "Save", "en")
        });
        TranslationPage { blocks: blocks.collect(), target: "zh-Hant".into(), ..TranslationPage::default() }
    }

    fn is_fine(change: impl FnOnce(&mut TranslateJob)) -> bool {
        let mut job = job(page(WHOLE, 2));
        change(&mut job);
        translation(&job, &picture(64, 40)).is_ok()
    }

    fn page_is_fine(change: impl FnOnce(&mut TranslationPage)) -> bool {
        is_fine(|job| change(job.page.as_mut().unwrap()))
    }

    #[test]
    fn takes_what_the_app_sends() {
        assert!(is_fine(|_| {}) && is_fine(|job| job.page = None));
        assert!(is_fine(|job| {
            job.source = Some("ja".into());
            job.model = Some(access("https://example.com"));
            job.lettered = Some(vec![1, 2]);
        }));
        assert!(is_fine(|job| job.page = Some(page(area(-0.5, 0.0, 65.0, 40.5), MOST_BLOCKS))));
    }

    #[test]
    fn refuses_areas_outside_of_the_picture() {
        for wrong in [
            area(60.0, 0.0, 10.0, 10.0),
            area(-9.0, 0.0, 10.0, 10.0),
            area(0.0, 0.0, f32::NAN, 1.0),
            area(0.0, 0.0, -5.0, 5.0),
            area(0.0, 0.0, f32::INFINITY, 1.0),
            area(1e30, 0.0, 1.0, 1.0),
        ] {
            assert!(!page_is_fine(|page| page.blocks[0].area = wrong), "{wrong:?}");
            assert!(!page_is_fine(|page| page.blocks[1].lines = vec![WHOLE, wrong]), "{wrong:?}");
            assert!(!page_is_fine(|page| page.blocks[1].mark = Some(wrong)), "{wrong:?}");
            assert!(!page_is_fine(|page| page.secrets = vec![vec![wrong]]), "{wrong:?}");
            assert!(!page_is_fine(|page| page.contacts = vec![wrong]), "{wrong:?}");
        }
    }

    #[test]
    fn refuses_everything_else_that_cannot_be() {
        assert!(!page_is_fine(|page| page.blocks[1].id = 1));
        assert!(!page_is_fine(|page| page.blocks[1].language = Some("e n".into())));
        assert!(!page_is_fine(|page| page.target = "../x".into()));
        assert!(!page_is_fine(|page| page.blocks[1].text = "a".repeat(MOST_LETTERS)));
        assert!(!is_fine(|job| job.page = Some(page(WHOLE, MOST_BLOCKS + 1))));
        assert!(!is_fine(|job| job.target = String::new()));
        assert!(!is_fine(|job| job.source = Some("../x".into())));
        assert!(!is_fine(|job| job.finished = vec![1; MOST_BLOCKS + 1]));
        let much = "k".repeat(9_000);
        assert!(!is_fine(|job| job.model = Some(ModelAccess { key: much.clone(), ..access("https://example.com") })));
        assert!(!is_fine(|job| job.model = Some(access(&much))));
        let mut access = access("https://example.com");
        access.options.extras = much;
        assert!(!is_fine(|job| job.model = Some(access)));
    }

    #[test]
    fn looks_at_the_texts_of_the_user_as_well() {
        let job = |text: String| LetterJob { scale: 2.0, page: page(WHOLE, 1), texts: [(1, text)].into() };
        assert!(letters(&job("移到垃圾桶".into()), &picture(64, 40)).is_ok());
        assert!(letters(&job("移".repeat(MOST_LETTERS + 1)), &picture(64, 40)).is_err());
        assert!(letters(&job("移到垃圾桶".into()), &picture(30, 40)).is_err());
    }
}
