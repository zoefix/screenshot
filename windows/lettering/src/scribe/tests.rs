use super::*;
use crate::frame::Frame;
use crate::page::Block;
use crate::patch::Patch;
use crate::room::BlockPlace;
use crate::stand_in::hand;
use crate::style::BlockStyle;

/// Entries of a menu, one below the other, with room for a single line of 364 points each.
fn scribe(families: &[usize]) -> PageScribe {
    let block = |(index, family): (usize, &usize)| {
        let area = Frame::new(20.0, 20.0 + 24.0 * index as f64, 80.0, 17.0);
        let room = Frame { right: 384.0, ..area };
        let middle = area.middle_y();
        let place = BlockPlace { area, room, depth: room.bottom, middle, is_centered: false, is_vertical: false };
        (index as u32 + 1, Block { style: BlockStyle::new(14.0), place, family: *family })
    };
    let blocks: BTreeMap<u32, Block> = families.iter().enumerate().map(block).collect();
    let ground = Ground { patch: Patch::default(), grays: None };
    let grounds = blocks.keys().map(|id| (*id, ground.clone())).collect();
    let page = MeasuredPage {
        openings: Vec::new(),
        wanted: blocks.keys().copied().collect(),
        blocks,
        hand: Arc::new(hand("zh-Hant")),
        scale: 2.0,
        size: (800, 400),
    };
    PageScribe::new(Arc::new(page), grounds)
}

/// In tenths of a point.
fn sizes(scribe: &PageScribe) -> Vec<i32> {
    scribe.typesets.values().map(|typeset| (10.0 * typeset.font.size).round() as i32).collect()
}

/// It has room at a size of 13 points, but not at one of 13 and a half.
fn a_little_long() -> String {
    "長".repeat(27) + "1"
}

#[test]
fn a_family_becomes_smaller_together() {
    let (mut scribe, long) = (scribe(&[0, 0, 0, 3]), a_little_long());
    let drafts = scribe.set(&[(1, "開啟"), (2, long.as_str()), (3, "儲存"), (4, "說明")]);
    assert!(drafts.iter().all(|draft| draft.has_place && !draft.is_truncated), "{drafts:?}");
    assert_eq!(sizes(&scribe), [130, 130, 130, 140]);
    // Whoever comes later belongs to the family as well.
    scribe.set(&[(1, "關閉")]);
    assert_eq!(sizes(&scribe)[0], 130);
}

#[test]
fn a_single_one_that_is_far_too_long_is_small_alone() {
    let (mut scribe, endless) = (scribe(&[0; 5]), "長".repeat(300));
    let drafts = scribe.set(&[(1, "開啟"), (2, endless.as_str()), (3, "儲存"), (4, "說明"), (5, "關閉")]);
    assert!(drafts[1].is_truncated && !drafts[0].is_truncated, "{drafts:?}");
    assert_eq!(sizes(&scribe), [140, 112, 140, 140, 140]);
}

#[test]
fn several_that_are_far_too_long_take_the_others_with_them() {
    let (mut scribe, endless) = (scribe(&[0; 5]), "長".repeat(300));
    let endless = endless.as_str();
    scribe.set(&[(1, "開啟"), (2, endless), (3, endless), (4, "說明"), (5, "關閉")]);
    assert_eq!(sizes(&scribe), [126, 112, 112, 126, 126]);
}

#[test]
fn a_block_that_still_has_its_letters_has_no_place() {
    let mut scribe = scribe(&[0, 0]);
    scribe.set(&[(1, "開啟"), (2, "儲存")]);
    scribe.grounds.remove(&1);
    let drafts = scribe.set(&[(1, "關閉"), (7, "沒有")]);
    assert!(drafts.iter().all(|draft| !draft.has_place));
    assert_eq!(scribe.typesets.keys().copied().collect::<Vec<u32>>(), [2]);
    assert!(scribe.draw(&[1, 7]).is_empty());
    assert_eq!(scribe.draw(&[2])[0].blocks.len(), 1);
}

#[test]
fn letters_on_a_photo_get_something_behind_them() {
    // White on a dark sky, on one with clouds in it, and dark letters on the same.
    assert_eq!(glow(0xFFFFFF, (10, 60)), None);
    assert_eq!(glow(0xFFFFFF, (10, 200)), Some(false));
    assert_eq!(glow(0x101010, (10, 200)), Some(true));
    assert_eq!(glow(0x101010, (180, 250)), None);
}
