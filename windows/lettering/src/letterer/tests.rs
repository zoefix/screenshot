use screenshot_image::Pixel;
use screenshot_reading::Area;
use screenshot_translation::{Atlas, Draft};

use super::*;
use crate::fonts::{Family, Font};
use crate::frame::{Frame, Part};
use crate::stand_in::{self, Made, colors, shown};

const QUESTION: &str = "Are you sure you want to delete this file?";
const INK: u32 = 0x1C1C1E;
const WHITE: Pixel = [255; 4];

fn interface(size: f64) -> Font {
    Font::new(Family::Interface, size)
}

/// A title, an address that stays, and the label of a button.
fn made(fonts: &Arc<dyn Fonts>) -> Made {
    let mut made = Made::new(fonts);
    made.write(QUESTION, &interface(16.0), (20.0, 40.0), INK);
    let address = made.write("https://example.com/help", &interface(14.0), (20.0, 70.0), INK);
    (address.is_kept, address.language) = (true, None);
    made.write("Delete the file", &interface(14.0), (20.0, 100.0), INK);
    made
}

/// Writes these texts in the picture. `wanted` are the only blocks that are asked for.
fn written(
    fonts: &Arc<dyn Fonts>,
    made: &Made,
    wanted: Option<&[u32]>,
    texts: &[(u32, &str)],
) -> (Vec<Draft>, Vec<Atlas>) {
    let (letterer, picture) = (DirectWrite::with(fonts.clone()), made.picture());
    let layout = letterer.measure(&picture, &made.page, wanted, &|| Ok(())).unwrap();
    let mut scribe = layout.erase(&picture, &|| Ok(())).unwrap();
    let drafts = scribe.set(texts);
    let ids: Vec<u32> = texts.iter().map(|(id, _)| *id).collect();
    (drafts, scribe.draw(&ids))
}

fn part(area: Area) -> Part {
    Part::around(area.into(), Part::new(0, 0, 800, 400))
}

fn drafts(places: &[(u32, bool)]) -> Vec<Draft> {
    places.iter().map(|&(id, has_place)| Draft { id, is_truncated: false, has_place }).collect()
}

fn check_places(fonts: &Arc<dyn Fonts>) {
    let made = made(fonts);
    let (found, atlases) = written(fonts, &made, None, &[(1, "好"), (3, "刪除檔案")]);
    assert_eq!(found, drafts(&[(1, true), (3, true)]));
    assert_eq!(atlases.iter().flat_map(|atlas| &atlas.blocks).map(|block| block.id).collect::<Vec<_>>(), [1, 3]);

    let (before, after) = (made.picture(), shown(&made.picture(), &atlases));
    let areas = [0, 1, 2].map(|index: usize| part(made.page.blocks[index].area));
    // The address is untouched, and behind the only character of the title there is nothing but paper.
    assert!(colors(&after, areas[1]) == colors(&before, areas[1]));
    let rest = Part::new(100, 40, 700, 60);
    assert!(colors(&after, rest).iter().all(|color| *color == WHITE));
    assert!(colors(&before, rest).iter().any(|color| *color != WHITE));
    // The translation is as dark as the original was, and where that was.
    assert!(colors(&after, areas[2]).iter().any(|color| color[1] < 60));
    assert!(colors(&after, areas[2]) != colors(&before, areas[2]));
}

#[test]
fn translations_take_the_place_of_the_originals() {
    check_places(&stand_in::fonts());
}

#[cfg(windows)]
#[test]
fn translations_take_the_place_of_the_originals_in_the_fonts_of_windows() {
    let fonts: Arc<dyn Fonts> = Arc::new(SystemFonts::default());
    check_places(&fonts);
}

#[test]
fn words_of_the_user_are_written_alone() {
    let fonts = stand_in::fonts();
    let made = made(&fonts);
    let (found, atlases) = written(&fonts, &made, Some(&[3, 9]), &[(3, "移到垃圾桶"), (9, "沒有這一塊"), (1, "好")]);
    // The first block was not asked for, and the last one does not exist.
    assert_eq!(found, drafts(&[(3, true), (9, false), (1, false)]));
    let (before, after) = (made.picture(), shown(&made.picture(), &atlases));
    let [title, button] = [0, 2].map(|index: usize| part(made.page.blocks[index].area));
    assert!(colors(&after, title) == colors(&before, title) && colors(&after, button) != colors(&before, button));

    let (found, atlases) = written(&fonts, &made, Some(&[]), &[]);
    assert!(found.is_empty() && atlases.is_empty());
}

#[test]
fn tells_what_the_originals_look_like() {
    let fonts = stand_in::fonts();
    let made = made(&fonts);
    let looks = DirectWrite::with(fonts.clone()).looks(&made.picture(), &made.page).unwrap();
    // The address stays, so nobody has looked at it.
    assert_eq!(looks.iter().map(|look| look.id).collect::<Vec<_>>(), [1, 3]);
    assert!((looks[0].size - 16.0).abs() < 0.6 && (looks[1].size - 14.0).abs() < 0.6, "{looks:?}");
    assert!(looks.iter().all(|look| (look.weight - 400.0).abs() < 100.0), "{looks:?}");
}

/// Something that is kept can still be written when somebody asks for it.
#[test]
fn a_kept_text_can_be_written_as_well() {
    let fonts = stand_in::fonts();
    let made = made(&fonts);
    let (found, atlases) = written(&fonts, &made, Some(&[2]), &[(2, "說明網頁")]);
    assert_eq!(found, drafts(&[(2, true)]));
    assert_eq!(atlases.iter().map(|atlas| atlas.blocks.len()).sum::<usize>(), 1);
}

/// "2." right in front of a text, the way people in China write it. The box of the text begins a pixel before its first
/// character.
#[test]
fn a_number_stays_in_front_of_its_text() {
    let fonts = stand_in::fonts();
    let mut made = Made::new(&fonts);
    let whole = made.write("2.选择文件夹", &interface(13.0), (20.0, 40.0), INK).area;
    // The number takes about three quarters of a character.
    let start = 40.0 + 0.756 * 26.0 + 0.9;
    let block = &mut made.page.blocks[0];
    (block.text, block.language) = ("选择文件夹".into(), Some("zh-Hans".into()));
    block.area = Area { x: start, width: whole.right() - start, ..whole };
    (block.lines, block.mark) = (vec![block.area], Some(Area { width: start - whole.x, ..whole }));
    let (found, atlases) = written(&fonts, &made, None, &[(1, "選擇資料夾")]);
    assert_eq!(found, drafts(&[(1, true)]));
    let (before, after) = (made.picture(), shown(&made.picture(), &atlases));
    let number = Part::around(Frame::new(38.0, whole.y.into(), 20.0, whole.height.into()), Part::new(0, 0, 800, 400));
    assert!(colors(&after, number) == colors(&before, number));
    assert!(colors(&before, number).iter().any(|color| *color != WHITE));
    let text = Part { left: number.right + 2, right: number.right + 120, ..number };
    assert!(colors(&after, text) != colors(&before, text));
}

/// Nobody knows where the letters of a slanted line are.
#[test]
fn a_text_without_lines_has_no_place() {
    let fonts = stand_in::fonts();
    let mut made = made(&fonts);
    made.page.blocks[0].lines.clear();
    let layout = DirectWrite::with(fonts.clone()).measure(&made.picture(), &made.page, None, &|| Ok(())).unwrap();
    assert!(layout.capacity(1) == 0 && layout.capacity(2) == 0 && layout.capacity(3) > 10 && layout.capacity(4) == 0);
    let (found, atlases) = written(&fonts, &made, None, &[(1, "好"), (3, "刪除檔案")]);
    assert_eq!(found, drafts(&[(1, false), (3, true)]));
    assert_eq!(atlases.len(), 1);
}

#[test]
fn a_text_takes_the_place_of_an_earlier_one() {
    let fonts = stand_in::fonts();
    let (made, letterer) = (made(&fonts), DirectWrite::with(fonts));
    let picture = made.picture();
    let layout = letterer.measure(&picture, &made.page, None, &|| Ok(())).unwrap();
    let mut scribe = layout.erase(&picture, &|| Ok(())).unwrap();
    let width = |scribe: &mut Box<dyn Scribe>, text: &str| {
        scribe.set(&[(3, text)]);
        scribe.draw(&[3])[0].blocks[0].area.width
    };
    // Both pictures have to cover the original.
    let (long, short) = (width(&mut scribe, "把這個檔案移到垃圾桶裡去"), width(&mut scribe, "刪除"));
    assert!(long > short + 40.0, "{long}, {short}");
    assert!(scribe.draw(&[1, 2, 4]).is_empty(), "these were never set");
}

#[test]
fn a_long_text_says_that_it_was_cut() {
    let fonts = stand_in::fonts();
    let text = "這段翻譯比原文長得多，".repeat(40);
    let (found, _) = written(&fonts, &made(&fonts), None, &[(1, text.as_str())]);
    assert_eq!(found, [Draft { id: 1, is_truncated: true, has_place: true }]);
}

#[test]
fn everything_stops_when_nobody_waits() {
    let (letterer, made) = (DirectWrite::with(stand_in::fonts()), made(&stand_in::fonts()));
    let picture = made.picture();
    let stop = || -> Result<(), Problem> { Err(Problem::Stopped) };
    assert_eq!(letterer.measure(&picture, &made.page, None, &stop).err(), Some(Problem::Stopped));
    let layout = letterer.measure(&picture, &made.page, None, &|| Ok(())).unwrap();
    assert_eq!(layout.erase(&picture, &stop).err(), Some(Problem::Stopped));
    let other = Picture::new(4, 4, 2.0, vec![0; 64]).unwrap();
    assert_eq!(layout.erase(&other, &|| Ok(())).err(), Some(Problem::Picture));
}

/// On other systems than Windows there are no fonts.
#[cfg(not(windows))]
#[test]
fn without_fonts_nothing_has_a_place() {
    let (made, letterer) = (made(&stand_in::fonts()), DirectWrite::default());
    let picture = made.picture();
    let layout = letterer.measure(&picture, &made.page, None, &|| Ok(())).unwrap();
    assert!(layout.capacity(1) > 0);
    let mut scribe = layout.erase(&picture, &|| Ok(())).unwrap();
    assert_eq!(scribe.set(&[(1, "好")]), drafts(&[(1, false)]));
    assert!(scribe.draw(&[1]).is_empty());
}

/// The program puts the first into the process that reads, where several threads use it.
#[test]
fn can_be_used_by_any_thread() {
    fn check<T: Send + Sync>() {}
    fn moves<T: Send + ?Sized>() {}
    check::<DirectWrite>();
    check::<Box<dyn Layout>>();
    moves::<dyn Scribe>();
}
