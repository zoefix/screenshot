use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::StitchResult::{Appended, Full, Lost, Unchanged};
use super::*;
use crate::pixel::Pixel;

const WIDTH: usize = 240;
const HEIGHT: usize = 300;

const WHITE: Pixel = [255; 4];
const GREY: Pixel = [230, 232, 235, 255];
const INK: Pixel = [40, 40, 40, 255];

/// An empty file of its own.
pub(super) struct TemporaryFile {
    pub(super) path: PathBuf,
}

impl TemporaryFile {
    pub(super) fn new() -> Self {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let number = COUNT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("screenshot-stitcher-{}-{number}", std::process::id()));
        fs::write(&path, "").unwrap();
        Self { path }
    }
}

impl Drop for TemporaryFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

/// Numbers without a pattern, the same ones every time.
struct Dice(u32);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 12) as usize % sides
    }
}

#[derive(Clone, PartialEq)]
struct Picture {
    pixels: Vec<Pixel>,
    width: usize,
    height: usize,
}

impl Picture {
    fn new(width: usize, height: usize, color: Pixel) -> Self {
        Self { pixels: vec![color; width * height], width, height }
    }

    fn fill(&mut self, [x, y, width, height]: [usize; 4], color: Pixel) {
        for row in self.pixels.chunks_exact_mut(self.width).skip(y).take(height) {
            row[x..x + width].fill(color);
        }
    }

    /// Letters 6 wide and 10 high, 2 apart, no two of them alike.
    fn text(&mut self, dice: &mut Dice, x: usize, y: usize, letters: usize) {
        for letter in 0..letters {
            for line in 0..5 {
                let dots = 1 + dice.roll(7);
                for dot in (0..3).filter(|dot| (dots >> dot) & 1 == 1) {
                    self.fill([x + letter * 8 + dot * 2, y + line * 2, 2, 2], INK);
                }
            }
        }
    }

    /// Paragraphs of text on white.
    fn article(seed: u32, width: usize, height: usize) -> Self {
        let mut dice = Dice(seed);
        let mut page = Self::new(width, height, WHITE);
        let most = (width - 24) / 8;
        for line in (0..(height - 16) / 18).filter(|line| line % 6 != 5) {
            let letters = most / 3 + dice.roll(most - most / 3 + 1);
            page.text(&mut dice, 8, 6 + line * 18, letters);
        }
        page
    }

    /// Rows of 20 lines that differ in nothing but their numbers.
    fn table(rows: usize) -> Self {
        const DIGITS: [[u8; 5]; 10] = [
            [7, 5, 5, 5, 7],
            [2, 6, 2, 2, 7],
            [7, 1, 7, 4, 7],
            [7, 1, 7, 1, 7],
            [5, 5, 7, 1, 1],
            [7, 4, 7, 1, 7],
            [7, 4, 7, 5, 7],
            [7, 1, 1, 1, 1],
            [7, 5, 7, 5, 7],
            [7, 5, 7, 1, 7],
        ];
        let mut page = Self::new(WIDTH, rows * 20, WHITE);
        for row in 0..rows {
            page.text(&mut Dice(5), 60, row * 20 + 4, 18);
            page.fill([0, row * 20 + 19, WIDTH, 1], GREY);
            for (place, unit) in [100, 10, 1].into_iter().enumerate() {
                for (line, dots) in DIGITS[row / unit % 10].into_iter().enumerate() {
                    for dot in (0..3).filter(|dot| (dots >> (2 - dot)) & 1 == 1) {
                        page.fill([8 + place * 8 + dot * 2, row * 20 + 4 + line * 2, 2, 2], INK);
                    }
                }
            }
        }
        page
    }

    fn rows(&self, rows: Range<usize>) -> Self {
        let pixels = self.pixels[rows.start * self.width..rows.end * self.width].to_vec();
        Self { pixels, width: self.width, height: rows.len() }
    }

    /// What a window shows of the page.
    fn view(&self, position: usize) -> Self {
        self.rows(position..position + HEIGHT)
    }

    fn above(mut self, other: &Self) -> Self {
        self.pixels.extend_from_slice(&other.pixels);
        self.height += other.height;
        self
    }

    /// With another picture on top, from the left edge on.
    fn covered_by(mut self, other: &Self, y: usize) -> Self {
        let rows = self.pixels.chunks_exact_mut(self.width).skip(y);
        for (row, cover) in rows.zip(other.pixels.chunks_exact(other.width)) {
            row[..other.width].copy_from_slice(cover);
        }
        self
    }

    /// Rows and columns exchanged.
    fn turned(&self) -> Self {
        let pixels = (0..self.pixels.len())
            .map(|index| self.pixels[index % self.height * self.width + index / self.height])
            .collect();
        Self { pixels, width: self.height, height: self.width }
    }

    fn image(&self) -> Image<'_> {
        Image::new(self.pixels.as_flattened(), self.width, self.height, self.width * 4).unwrap()
    }
}

/// A stitcher and its file.
struct Capture {
    stitcher: Stitcher,
    _file: TemporaryFile,
}

impl Capture {
    fn new(width: usize, height: usize, is_horizontal: bool, scale: f64) -> Self {
        let file = TemporaryFile::new();
        let stitcher = Stitcher::new(&file.path, width, height, is_horizontal, scale).unwrap();
        Self { stitcher, _file: file }
    }

    fn add(&mut self, picture: &Picture) -> StitchStep {
        self.stitcher.add(&picture.image()).unwrap()
    }

    fn settle(&mut self, picture: &Picture) -> Option<StitchStep> {
        self.stitcher.settle(&picture.image()).unwrap()
    }

    fn picture(&self) -> Picture {
        let image = self.stitcher.image().unwrap();
        let pixels = (0..image.height()).flat_map(|y| image.row(y).to_vec()).collect();
        Picture { pixels, width: image.width(), height: image.height() }
    }
}

fn vertical() -> Capture {
    Capture::new(WIDTH, HEIGHT, false, 1.0)
}

/// Positions from the beginning to `end`, at most `step` apart.
fn downwards(dice: &mut Dice, step: usize, end: usize) -> Vec<usize> {
    let mut positions = vec![0];
    while let Some(&last) = positions.last()
        && last < end
    {
        positions.push(end.min(last + 1 + dice.roll(step)));
    }
    positions
}

/// Whether two pictures are the same, apart from some rectangles.
fn is_same(a: &Picture, b: &Picture, except: &[[usize; 4]]) -> bool {
    let blank = |picture: &Picture| {
        let mut picture = picture.clone();
        for rect in except {
            picture.fill(*rect, WHITE);
        }
        picture
    };
    blank(a) == blank(b)
}

#[test]
fn scrolling_down_gives_the_whole_page() {
    for (seed, scale) in [(1, 1.0), (2, 1.0), (3, 2.0)] {
        let page = Picture::article(seed, WIDTH, 2400);
        let mut capture = Capture::new(WIDTH, HEIGHT, false, scale);
        for position in downwards(&mut Dice(seed), 200, 2100) {
            let step = StitchStep { result: Appended, length: position + HEIGHT, position };
            assert_eq!(capture.add(&page.view(position)), step, "seed {seed}");
        }
        assert!(capture.picture() == page, "seed {seed}");
    }
}

#[test]
fn a_header_and_a_footer_stay_where_they_are() {
    let mut dice = Dice(11);
    let (mut header, mut footer) = (Picture::new(WIDTH, 30, GREY), Picture::new(WIDTH, 24, GREY));
    header.text(&mut dice, 8, 10, 24);
    footer.text(&mut dice, 8, 7, 26);
    let page = Picture::article(4, WIDTH, 2000);
    let shown = HEIGHT - 30 - 24;
    let mut capture = vertical();
    for position in downwards(&mut dice, 150, 2000 - shown) {
        let picture = header.clone().above(&page.rows(position..position + shown)).above(&footer);
        let step = capture.add(&picture);
        assert_eq!(step, StitchStep { result: Appended, length: position + HEIGHT, position });
        let complete = header.clone().above(&page.rows(0..position + shown)).above(&footer);
        assert!(capture.picture() == complete, "the image should be complete after every picture");
    }
}

#[test]
fn a_table_scrolls_under_its_header() {
    let mut dice = Dice(21);
    let (mut header, mut footer) = (Picture::new(WIDTH, 30, GREY), Picture::new(WIDTH, 24, GREY));
    header.text(&mut dice, 8, 10, 24);
    footer.text(&mut dice, 8, 7, 26);
    let page = Picture::table(100);
    let shown = HEIGHT - 30 - 24;
    let mut capture = vertical();
    let mut position = 0;
    // Now and then by whole rows, after which only the numbers have changed.
    for movement in [0, 33, 60, 1, 46, 20, 75, 5, 80, 17, 100, 63, 40, 90] {
        position += movement;
        let picture = header.clone().above(&page.rows(position..position + shown)).above(&footer);
        let step = capture.add(&picture);
        assert_eq!(step, StitchStep { result: Appended, length: position + HEIGHT, position }, "by {movement}");
    }
    assert!(capture.picture() == header.above(&page.rows(0..position + shown)).above(&footer));
}

#[test]
fn a_side_bar_does_not_hold_it_up() {
    let mut dice = Dice(22);
    let mut side_bar = Picture::new(70, HEIGHT, GREY);
    for item in 0..16 {
        side_bar.text(&mut dice, 6, 6 + item * 18, 7);
    }
    let page = Picture::article(15, WIDTH, 2400);
    let mut capture = vertical();
    for position in downwards(&mut dice, 100, 2100) {
        let step = capture.add(&page.view(position).covered_by(&side_bar, 0));
        assert_eq!(step, StitchStep { result: Appended, length: position + HEIGHT, position });
    }
    assert!(is_same(&capture.picture(), &page, &[[0, 0, 70, 2400]]));
}

#[test]
fn what_appears_later_does_not_stay_in_the_middle() {
    let mut dice = Dice(12);
    let (mut header, mut footer) = (Picture::new(WIDTH, 36, GREY), Picture::new(WIDTH, 40, GREY));
    header.text(&mut dice, 8, 12, 20);
    footer.text(&mut dice, 8, 14, 22);
    let page = Picture::article(5, WIDTH, 2400);
    for step in [120, 160] {
        let mut capture = vertical();
        let positions = downwards(&mut dice, step, 2100);
        for (index, &position) in positions.iter().enumerate() {
            let mut picture = page.view(position);
            if index >= 3 {
                picture = picture.covered_by(&header, 0);
            }
            if index >= 5 {
                picture = picture.covered_by(&footer, HEIGHT - 40);
            }
            assert_eq!(capture.add(&picture).result, Appended, "picture {index}");
        }
        assert!(capture.picture() == page.rows(0..2360).above(&footer));
    }
}

/// Some programs paint a page that has moved on in two steps, and somebody may look at it between them: below `line` it is
/// still where it was before.
fn half_painted(page: &Picture, before: usize, position: usize, line: usize) -> Picture {
    page.rows(position..position + line).above(&page.rows(before + line..before + HEIGHT))
}

/// On a system that may show such a page.
fn doubtful() -> Capture {
    let mut capture = vertical();
    capture.stitcher.expect_halves();
    capture
}

#[test]
fn a_page_that_is_painted_in_two_steps_is_right_in_the_end() {
    let page = Picture::article(15, WIDTH, 2400);
    for line in [20, 100, 145, 155, 170, 190, 240, 285] {
        let mut capture = doubtful();
        capture.add(&page.view(0));
        for position in [90, 130, 270] {
            let before = capture.stitcher.length - HEIGHT;
            capture.add(&half_painted(&page, before, position, line));
            let StitchStep { length, position: now, .. } = capture.add(&page.view(position));
            assert_eq!((length, now), (position + HEIGHT, position), "{line}");
            capture.settle(&page.view(position));
            assert!(capture.picture() == page.rows(0..position + HEIGHT), "{line}, at {position}");
        }
    }
}

/// Lets somebody scroll through many pages, and counts those that are wrong in the end. One of ten pictures is only half
/// painted, and the same place is seen once more after that.
fn wrong_pages(page: impl Fn(u32) -> Picture, step: usize) -> usize {
    let is_wrong = |seed: &u32| {
        let (page, mut dice, mut capture) = (page(*seed), Dice(seed * 7919 + 21), doubtful());
        capture.add(&page.view(0));
        for pair in downwards(&mut dice, step, 1200).windows(2) {
            if dice.roll(10) == 0 {
                capture.add(&half_painted(&page, pair[0], pair[1], dice.roll(HEIGHT)));
            }
            capture.add(&page.view(pair[1]));
        }
        capture.settle(&page.view(1200));
        capture.picture() != page.rows(0..1200 + HEIGHT)
    };
    (0..100).filter(is_wrong).count()
}

/// Something may look like that for good, such as two parts of a page that scroll by themselves.
#[test]
fn what_still_looks_half_painted_at_rest_is_in_the_image() {
    let page = Picture::article(15, WIDTH, 2400);
    let mut capture = doubtful();
    capture.add(&page.view(0));
    let strange = half_painted(&page, 0, 90, 200);
    assert_eq!(capture.add(&strange), StitchStep { result: Unchanged, length: HEIGHT, position: 0 });
    let step = StitchStep { result: Appended, length: HEIGHT + 90, position: 90 };
    assert_eq!(capture.settle(&strange), Some(step));
    assert!(capture.picture() == page.rows(0..90).above(&strange));
}

/// Nobody can tell for every single picture. Without any doubts, about half of these pages are wrong.
#[test]
fn a_page_may_be_painted_in_two_steps_again_and_again() {
    let article = |seed| Picture::article(100 + seed, WIDTH, 1500);
    assert_eq!(wrong_pages(article, 90), 0);
    assert!(wrong_pages(article, 200) <= 1);
    assert!(wrong_pages(|_| Picture::table(75), 90) <= 1);
}

/// Whatever stands still or moves by itself is no page that is half painted, and nothing of the page gets lost.
#[test]
fn parts_that_do_not_scroll_are_not_taken_for_a_page_that_is_half_painted() {
    for size in [30, 90, 120] {
        let (page, bar) = (Picture::article(22, WIDTH, 1500), Picture::article(23, WIDTH, size));
        let (mut with_header, mut with_footer, mut with_video) = (doubtful(), doubtful(), doubtful());
        let mut dice = Dice(24);
        let show = |capture: &mut Capture, view: &Picture| assert_ne!(capture.add(view).result, Lost, "{size}");
        for position in downwards(&mut dice, 80, 1100) {
            show(&mut with_header, &bar.clone().above(&page.rows(position + size..position + HEIGHT)));
            show(&mut with_footer, &page.rows(position..position + HEIGHT - size).above(&bar));
            let mut frame = page.clone();
            for pixel in frame.pixels[600 * WIDTH..(600 + size) * WIDTH].iter_mut() {
                *pixel = [dice.roll(256) as u8, dice.roll(256) as u8, 90, 255];
            }
            show(&mut with_video, &frame.view(position));
        }
        with_footer.settle(&page.rows(1100..1100 + HEIGHT - size).above(&bar));
        assert!(with_header.picture() == bar.clone().above(&page.rows(size..1400)), "{size}");
        assert!(with_footer.picture() == page.rows(0..1400 - size).above(&bar), "{size}");
        assert!(is_same(&with_video.picture(), &page.rows(0..1400), &[[0, 600, WIDTH, size]]), "{size}");
    }
}

/// The rows of a table look the same at many places.
#[test]
fn a_table_is_not_taken_for_a_page_that_is_half_painted() {
    let page = Picture::table(70);
    let mut capture = doubtful();
    for position in downwards(&mut Dice(25), 110, 1100) {
        assert_eq!(capture.add(&page.view(position)).result, Appended, "at {position}");
    }
    assert!(capture.picture() == page);
}

/// What changes at the end is newer than what was there, such as an image that arrives late. Further up something may
/// have come that covers the page.
#[test]
fn what_arrives_late_at_the_end_is_in_the_image() {
    let page = Picture::article(16, WIDTH, 1200);
    let mut waiting = page.clone();
    waiting.fill([20, 660, 200, 100], GREY);
    let mut capture = vertical();
    for position in [0, 200, 400, 500] {
        capture.add(&waiting.view(position));
    }
    assert!(capture.settle(&page.view(500)).is_some() && capture.picture() == page.rows(0..800));
    let mut header = Picture::new(WIDTH, 40, GREY);
    header.text(&mut Dice(17), 8, 14, 22);
    assert_eq!(capture.settle(&page.view(500).covered_by(&header, 0)), None);
    assert!(capture.picture() == page.rows(0..800));
    // Somebody has gone back a little, and comes to rest there.
    for position in [500, 430] {
        capture.add(&page.view(position));
    }
    assert!(capture.settle(&page.view(430)).is_none() && capture.picture() == page.rows(0..800));
}

/// Nobody knows what scrolls as long as nothing has.
#[test]
fn the_first_picture_stays_as_it_is() {
    let mut capture = vertical();
    let (first, second) = (Picture::article(18, WIDTH, HEIGHT), Picture::article(19, WIDTH, HEIGHT));
    assert!(capture.settle(&first).is_none() && capture.stitcher.length == 0);
    capture.add(&first);
    assert_eq!((capture.settle(&second), capture.settle(&first)), (None, None));
    assert!(capture.picture() == first);
}

#[test]
fn a_button_that_floats_over_the_page_appears_once() {
    let page = Picture::article(6, WIDTH, 2400);
    let with_button = |mut picture: Picture, y: usize| {
        picture.fill([170, y + 220, 40, 40], [200, 90, 30, 255]);
        picture.text(&mut Dice(3), 178, y + 235, 3);
        picture
    };
    let mut capture = vertical();
    for position in downwards(&mut Dice(13), 100, 2100) {
        assert_eq!(capture.add(&with_button(page.view(position), 0)).result, Appended);
    }
    assert!(capture.picture() == with_button(page, 2100));
}

#[test]
fn going_back_and_forth_changes_nothing_but_the_end() {
    let page = Picture::article(7, WIDTH, 2400);
    let mut dice = Dice(14);
    let mut capture = vertical();
    let (mut position, mut furthest) = (0, 0);
    capture.add(&page.view(0));
    for _ in 0..150 {
        position = (position + dice.roll(340)).saturating_sub(150).min(2100);
        let result = if position > furthest { Appended } else { Unchanged };
        furthest = furthest.max(position);
        let step = StitchStep { result, length: furthest + HEIGHT, position };
        assert_eq!(capture.add(&page.view(position)), step);
    }
    assert!(furthest > 1000, "the dice should lead further than {furthest}");
    assert!(capture.picture() == page.rows(0..furthest + HEIGHT));
}

#[test]
fn what_lies_before_the_beginning_is_ignored() {
    let page = Picture::article(8, WIDTH, 2400);
    let mut capture = vertical();
    for (position, result, begins) in [
        (600, Appended, 0),
        (450, Unchanged, 0),
        (270, Unchanged, 0),
        (90, Unchanged, 0),
        (280, Unchanged, 0),
        (470, Unchanged, 0),
        (640, Appended, 40),
        (800, Appended, 200),
    ] {
        let step = capture.add(&page.view(position));
        assert_eq!((step.result, step.position), (result, begins), "at {position}");
    }
    assert!(capture.picture() == page.rows(600..1100));
}

#[test]
fn after_a_jump_it_goes_on_where_pictures_fit_again() {
    let page = Picture::article(9, WIDTH, 2400);
    let mut capture = vertical();
    for (position, result, begins) in [
        (0, Appended, 0),
        (150, Appended, 150),
        (320, Appended, 320),
        (480, Appended, 480),
        // Too fast.
        (1500, Lost, 480),
        (1700, Lost, 480),
        // Somewhere in what is known, far away from the last picture that fitted.
        (60, Unchanged, 60),
        (170, Unchanged, 170),
        // Over the end, but not next to the last one.
        (590, Appended, 590),
        (700, Appended, 700),
    ] {
        let step = capture.add(&page.view(position));
        assert_eq!((step.result, step.position), (result, begins), "at {position}");
    }
    assert!(capture.picture() == page.rows(0..1000));
}

#[test]
fn tells_the_rows_of_a_table_apart() {
    let page = Picture::table(150);
    for (seed, step) in [(15, 100), (16, 60)] {
        let mut capture = vertical();
        for position in downwards(&mut Dice(seed), step, 2700) {
            let step = StitchStep { result: Appended, length: position + HEIGHT, position };
            assert_eq!(capture.add(&page.view(position)), step);
        }
        assert!(capture.picture() == page);
    }
    // Scrolling by whole rows changes only the numbers.
    let mut capture = vertical();
    for position in (0..=2700).step_by(60) {
        assert_eq!(capture.add(&page.view(position)).result, Appended, "at {position}");
    }
    assert!(capture.picture() == page);
}

#[test]
fn does_not_guess_where_everything_looks_the_same() {
    let row = Picture::table(1);
    let page = (1..60).fold(row.clone(), |page, _| page.above(&row));
    let mut capture = vertical();
    for (position, result) in [(0, Appended), (7, Lost), (40, Unchanged), (90, Lost), (133, Lost), (200, Unchanged)] {
        let step = capture.add(&page.view(position));
        assert_eq!(step, StitchStep { result, length: HEIGHT, position: 0 }, "at {position}");
    }
}

#[test]
fn a_highlight_that_follows_the_pointer_is_no_movement() {
    let page = Picture::table(15);
    let mut capture = vertical();
    for row in [2, 7, 3, 12] {
        let mut picture = page.clone();
        for pixel in picture.pixels[row * 20 * WIDTH..][..19 * WIDTH].iter_mut().filter(|pixel| **pixel == WHITE) {
            *pixel = [255, 230, 210, 255];
        }
        let result = if row == 2 { Appended } else { Unchanged };
        assert_eq!(capture.add(&picture), StitchStep { result, length: HEIGHT, position: 0 });
    }
}

#[test]
fn moving_parts_do_not_disturb_it() {
    let page = Picture::article(10, WIDTH, 2400);
    let (video, caret) = ([60, 1000, 100, 90], [150, 700, 2, 14]);
    let mut dice = Dice(17);
    let mut capture = vertical();
    for (index, position) in downwards(&mut dice, 150, 2100).into_iter().enumerate() {
        let mut frame = page.clone();
        for y in 1000..1090 {
            for x in 60..160 {
                frame.pixels[y * WIDTH + x] = [dice.roll(256) as u8, dice.roll(256) as u8, dice.roll(256) as u8, 255];
            }
        }
        if index.is_multiple_of(2) {
            frame.fill(caret, INK);
        }
        let mut picture = frame.view(position);
        // The scroll bar goes down while the page goes up.
        picture.fill([229, position * 260 / 2100, 8, 40], [150, 150, 150, 255]);
        assert_eq!(capture.add(&picture).result, Appended, "at {position}");
    }
    assert!(is_same(&capture.picture(), &page, &[video, caret, [224, 0, 16, 2400]]));
}

#[test]
fn nothing_moves_while_something_plays() {
    let page = Picture::article(11, WIDTH, HEIGHT);
    let mut dice = Dice(18);
    let mut capture = vertical();
    capture.add(&page);
    for _ in 0..5 {
        let mut picture = page.clone();
        for y in 100..170 {
            for x in 50..180 {
                picture.pixels[y * WIDTH + x] = [dice.roll(256) as u8, dice.roll(256) as u8, 90, 255];
            }
        }
        assert_eq!(capture.add(&picture), StitchStep { result: Unchanged, length: HEIGHT, position: 0 });
    }
    assert!(capture.picture() == page);
}

#[test]
fn stitches_sideways_as_well() {
    let page = Picture::article(12, WIDTH, 2000);
    let mut capture = Capture::new(HEIGHT, WIDTH, true, 1.0);
    let mut furthest = 0;
    // Once back and forth on the way.
    for position in [0, 120, 290, 370, 230, 410, 590, 650, 830, 1000, 1170, 1171, 1350, 1520, 1700] {
        let result = if position == 230 { Unchanged } else { Appended };
        furthest = furthest.max(position);
        let step = StitchStep { result, length: furthest + HEIGHT, position };
        assert_eq!(capture.add(&page.view(position).turned()), step);
    }
    assert!(capture.picture() == page.turned());
}

#[test]
fn a_photo_is_as_good_as_text() {
    let mut dice = Dice(20);
    let mut page = Picture::new(WIDTH, 1500, WHITE);
    for (index, pixel) in page.pixels.iter_mut().enumerate() {
        let light = (index / WIDTH / 8) as u8;
        *pixel = [light + dice.roll(12) as u8, 90, 255 - light, 255];
    }
    let mut capture = vertical();
    for position in downwards(&mut dice, 240, 1200) {
        assert_eq!(capture.add(&page.view(position)).result, Appended);
    }
    assert!(capture.picture() == page);
}

/// What the system does to colors that the display cannot show exactly, never twice in the same way.
fn with_noise(mut picture: Picture, dice: &mut Dice) -> Picture {
    for channel in picture.pixels.iter_mut().flat_map(|pixel| &mut pixel[..3]) {
        *channel = channel.saturating_add(dice.roll(3) as u8).saturating_sub(1);
    }
    picture
}

fn is_about(a: &Picture, b: &Picture) -> bool {
    let channels = |picture: &Picture| picture.pixels.as_flattened().to_vec();
    a.height == b.height && channels(a).into_iter().zip(channels(b)).all(|(a, b)| a.abs_diff(b) <= 1)
}

#[test]
fn a_little_noise_does_no_harm() {
    let mut dice = Dice(31);
    // Lines of one color, as wide as the page.
    let mut stripes = Picture::new(WIDTH, 1500, WHITE);
    for y in (0..1500).step_by(5) {
        let color = [dice.roll(256) as u8, dice.roll(256) as u8, dice.roll(256) as u8, 255];
        stripes.fill([0, y, WIDTH, 5], color);
    }
    for (name, page) in
        [("text", Picture::article(16, WIDTH, 1500)), ("table", Picture::table(75)), ("stripes", stripes)]
    {
        // From the beginning, or only from somewhere on.
        for from in [0, 700] {
            for is_horizontal in [false, true] {
                let (width, height) = if is_horizontal { (HEIGHT, WIDTH) } else { (WIDTH, HEIGHT) };
                let mut capture = Capture::new(width, height, is_horizontal, 1.0);
                for position in downwards(&mut dice, 170, 1200) {
                    let view = page.view(position);
                    let view = if position >= from { with_noise(view, &mut dice) } else { view };
                    let step = capture.add(&if is_horizontal { view.turned() } else { view });
                    let expected = StitchStep { result: Appended, length: position + HEIGHT, position };
                    assert_eq!(step, expected, "{name}, noise from {from}");
                }
                let page = if is_horizontal { page.turned() } else { page.clone() };
                assert!(is_about(&capture.picture(), &page), "{name}, noise from {from}");
            }
        }
    }
}

#[test]
fn it_does_not_guess_because_of_noise() {
    let mut dice = Dice(32);
    for (name, page) in [("text", Picture::article(17, WIDTH, 2400)), ("table", Picture::table(120))] {
        let mut capture = vertical();
        let (mut furthest, mut lost) = (0, 0);
        capture.add(&with_noise(page.view(0), &mut dice));
        for _ in 0..120 {
            // A few lines further, somewhere near, or anywhere.
            let position = match dice.roll(3) {
                0 => furthest + dice.roll(40),
                1 => (furthest + dice.roll(500)).saturating_sub(250),
                _ => dice.roll(2100),
            };
            let position = position.min(2100);
            let step = capture.add(&with_noise(page.view(position), &mut dice));
            match step.result {
                Lost => lost += 1,
                Appended => assert!(position > furthest && step.position == position, "{name} at {position}: {step:?}"),
                // From one row of a table to another only the numbers change, as on a page that stands still.
                _ if name == "table" && step.position != position => {
                    assert!((position - step.position).is_multiple_of(20))
                }
                _ => assert!(position <= furthest && step.position == position, "{name} at {position}: {step:?}"),
            }
            if step.result == Appended {
                furthest = position;
            }
        }
        assert!(furthest > 600 && lost > 10, "{name}: it got as far as {furthest} and lost {lost}");
        assert!(is_about(&capture.picture(), &page.rows(0..furthest + HEIGHT)), "{name}");
    }
}

#[test]
fn noise_alone_is_no_movement() {
    let mut dice = Dice(33);
    let page = Picture::article(18, WIDTH, HEIGHT);
    let mut capture = vertical();
    capture.add(&page);
    for _ in 0..4 {
        let step = capture.add(&with_noise(page.clone(), &mut dice));
        assert_eq!(step, StitchStep { result: Unchanged, length: HEIGHT, position: 0 });
    }
    assert!(capture.picture() == page);
}

#[test]
fn stops_at_the_greatest_length() {
    const LINES: usize = 1500;
    let page = Picture::article(13, 80, 61_000);
    let mut capture = Capture::new(80, LINES, false, 1.0);
    let mut add = |position: usize| {
        let step = capture.add(&page.rows(position..position + LINES));
        (step.result, step.length, step.position)
    };
    for position in (0..=57_600).step_by(1200) {
        assert_eq!(add(position), (Appended, position + LINES, position));
    }
    assert_eq!(add(58_800), (Full, 59_100, 57_600));
    assert_eq!(add(20_000), (Unchanged, 59_100, 20_000));
    assert_eq!(add(58_500), (Appended, 60_000, 58_500));
    assert_eq!(add(58_600), (Full, 60_000, 58_500));
    assert!(capture.picture() == page.rows(0..60_000));
}

#[cfg(unix)]
#[test]
fn a_full_disk_ends_the_image_and_harms_nothing() {
    let page = Picture::article(14, WIDTH, 2700);
    let mut capture = vertical();
    capture.stitcher.image.reserve = u64::MAX;
    let mut last = 0;
    for position in (0..=1700).step_by(100) {
        assert_eq!(capture.add(&page.view(position)).result, Appended);
        last = position + HEIGHT;
    }
    assert_eq!(capture.add(&page.view(1800)), StitchStep { result: Full, length: last, position: 1700 });
    assert!(capture.picture() == page.rows(0..last));

    capture.stitcher.image.reserve = 0;
    assert_eq!(capture.add(&page.view(1850)).result, Appended);
    assert_eq!(capture.add(&page.view(2000)).result, Appended);
    assert!(capture.picture() == page.rows(0..2300));
}

#[test]
fn refuses_what_does_not_belong_to_it() {
    let mut capture = vertical();
    assert!(capture.stitcher.image().is_err(), "there is nothing yet");
    let small = Picture::new(WIDTH, HEIGHT - 1, WHITE);
    assert_eq!(capture.stitcher.add(&small.image()), Err(InvalidArgument));

    let file = TemporaryFile::new();
    for (width, height, scale) in
        [(0, 100, 1.0), (100, 1, 1.0), (100, 20_000, 1.0), (100, 100, f64::NAN), (100, 100, 0.0)]
    {
        assert!(Stitcher::new(&file.path, width, height, false, scale).is_err());
    }
    assert!(Stitcher::new(&file.path.join("missing"), 100, 100, false, 1.0).is_err());
    assert!(Stitcher::new(&file.path, 100, 100, false, 1.0).is_ok(), "the file was not touched before");
}
