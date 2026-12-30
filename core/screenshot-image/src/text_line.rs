//! Finds the line of text at a point, so that a highlighter can follow it.
//!
//! Text is ink on a flat background. Around the word at the point there are rows without ink above and below, and the
//! line goes on to both sides for as long as the next word is not too far away.

use std::ops::{Range, RangeInclusive};

use crate::elements::Rect;
use crate::image::Image;
use crate::pixel::{self, Pixel};

/// The smallest difference between ink and background, in any channel.
const CONTRAST: u8 = 24;

/// The smallest part of the surroundings a background fills, in percent.
const BACKGROUND: usize = 20;

/// The largest part of a line that is ink, in percent. Beyond that it is a picture or a surface.
const INK: usize = 75;

/// Lengths in points. How far to look up and down for the ends of the line.
const REACH: f64 = 60.0;
/// How far to look to both sides for the closest word, and how far above or below the line the point may be.
const ASIDE: f64 = 28.0;
const SNAP: f64 = 6.0;
/// The gap that ends a word.
const WORD_GAP: f64 = 3.0;
/// Whatever is taller than this may be a border next to the text, so something else is a better start.
const TALL: f64 = 16.0;
const LEAST_HEIGHT: f64 = 4.0;

/// The box of the line of text at a pixel, or none. `scale` is the number of pixels per point.
pub fn text_line_at(screen: &Image<'_>, scale: f64, x: usize, y: usize) -> Option<Rect> {
    if x >= screen.width() || y >= screen.height() || !(0.5..=8.0).contains(&scale) {
        return None;
    }
    let pixels = |points: f64| ((points * scale).round() as usize).max(1);
    let near = |place: usize, points: f64, limit: usize| {
        place.saturating_sub(pixels(points))..limit.min(place + pixels(points) + 1)
    };
    let surroundings = (near(x, ASIDE, screen.width()), near(y, SNAP, screen.height()));
    backgrounds(screen, &surroundings, pixels(0.5)).into_iter().find_map(|background| {
        let page = Page {
            screen,
            background,
            rows: near(y, REACH, screen.height()),
            tall: pixels(TALL),
            word_gap: pixels(WORD_GAP),
            heights: pixels(LEAST_HEIGHT)..=pixels(REACH),
        };
        page.line((x, y), &surroundings)
    })
}

/// The colors that fill much of the surroundings, the most frequent one first. Inside of a thick letter that is the
/// ink, so there may be two to try.
fn backgrounds(screen: &Image<'_>, (columns, rows): &(Range<usize>, Range<usize>), step: usize) -> Vec<Pixel> {
    let mut colors: Vec<Pixel> =
        rows.clone().step_by(step).flat_map(|y| screen.row(y)[columns.clone()].iter().step_by(step).copied()).collect();
    colors.sort_unstable();
    let mut frequent: Vec<(usize, Pixel)> = colors
        .chunk_by(|a, b| a == b)
        .filter(|same| same.len() * 100 >= colors.len() * BACKGROUND)
        .map(|same| (same.len(), same[0]))
        .collect();
    frequent.sort_unstable();
    frequent.into_iter().rev().take(2).map(|(_, color)| color).collect()
}

/// The box of the line as far as it is known.
#[derive(Debug, Clone, Copy)]
struct Line {
    left: usize,
    right: usize,
    top: usize,
    bottom: usize,
}

impl Line {
    fn height(&self) -> usize {
        self.bottom - self.top
    }
}

/// What a column of pixels has to do with a line that crosses it.
enum Column {
    Blank,
    /// Part of a letter, with its upper and its lower end.
    Text(usize, usize),
    /// Something that reaches far beyond the line on one side, such as a letter of the line above that touches it.
    Foreign,
    /// Something that crosses the line: a border, or the end of the surface the text is on.
    Wall,
}

/// The picture of the screen, seen as ink on a background.
struct Page<'a> {
    screen: &'a Image<'a>,
    background: Pixel,
    /// All that is looked at.
    rows: Range<usize>,
    tall: usize,
    word_gap: usize,
    /// How high a line may be.
    heights: RangeInclusive<usize>,
}

impl Page<'_> {
    fn is_ink(&self, x: usize, y: usize) -> bool {
        pixel::difference(self.screen.row(y)[x], self.background) > CONTRAST
    }

    fn count(&self, columns: &Range<usize>, y: usize) -> usize {
        let ink = |pixel: &&Pixel| pixel::difference(**pixel, self.background) > CONTRAST;
        self.screen.row(y)[columns.clone()].iter().filter(ink).count()
    }

    fn line(&self, (x, y): (usize, usize), (columns, rows): &(Range<usize>, Range<usize>)) -> Option<Rect> {
        let start = self.closest(x, columns, rows)?;
        let word = self.word(start, columns, rows);
        let is_high = |core: &Range<usize>| self.heights.contains(&core.len());
        // Next to a dash or a dot only the words around it tell how high the line is.
        let core = self.core(&word, y, rows).filter(is_high);
        let core = core.or_else(|| self.core(columns, y, rows).filter(is_high))?;

        let mut line = Line { left: usize::MAX, right: 0, top: core.start, bottom: core.end };
        self.extend(&mut line, &core, start..self.screen.width());
        self.extend(&mut line, &core, (0..start).rev());
        if line.left >= line.right {
            return None;
        }
        line.top -= self.marks((self.rows.start..line.top).rev(), &line);
        line.bottom += self.marks(line.bottom..self.rows.end, &line);

        let (width, height) = (line.right - line.left, line.height());
        let ink: usize = (line.top..line.bottom).map(|y| self.count(&(line.left..line.right), y)).sum();
        let is_text = self.heights.contains(&height) && width >= self.word_gap && ink * 100 <= width * height * INK;
        is_text.then_some(Rect { x: line.left as i32, y: line.top as i32, width: width as i32, height: height as i32 })
    }

    /// The column with ink that is closest to the point, preferably not one of something tall.
    fn closest(&self, x: usize, columns: &Range<usize>, rows: &Range<usize>) -> Option<usize> {
        let closest = |fits: &dyn Fn(usize) -> bool| {
            let sides = (0..columns.len()).flat_map(|distance| [x.checked_sub(distance), Some(x + distance)]);
            sides.flatten().find(|x| columns.contains(x) && fits(*x))
        };
        let is_short = |x: usize| {
            rows.clone().find(|&y| self.is_ink(x, y)).is_some_and(|first| {
                let above = (self.rows.start..first).rev().take_while(|&y| self.is_ink(x, y)).count();
                let below = (first..self.rows.end).take_while(|&y| self.is_ink(x, y)).count();
                above + below < self.tall
            })
        };
        closest(&is_short).or_else(|| closest(&|x| rows.clone().any(|y| self.is_ink(x, y))))
    }

    /// The columns of the word around `start`.
    fn word(&self, start: usize, columns: &Range<usize>, rows: &Range<usize>) -> Range<usize> {
        let has_ink = |x: usize| rows.clone().any(|y| self.is_ink(x, y));
        let (mut left, mut right) = (start, start + 1);
        for x in (columns.start..start).rev() {
            if has_ink(x) {
                left = x;
            } else if left - x > self.word_gap {
                break;
            }
        }
        for x in start + 1..columns.end {
            if has_ink(x) {
                right = x + 1;
            } else if x + 1 - right > self.word_gap {
                break;
            }
        }
        left..right
    }

    /// The rows of the line, going by some of its columns. Rows with hardly any ink do not belong to it: a few strokes
    /// stick out of every line, and those of the next one may touch them.
    fn core(&self, columns: &Range<usize>, y: usize, near: &Range<usize>) -> Option<Range<usize>> {
        let counts: Vec<usize> = self.rows.clone().map(|y| self.count(columns, y)).collect();
        let count = |y: usize| counts[y - self.rows.start];
        let most = near.clone().map(count).max()?;
        let has_ink = |y: usize| count(y) * 10 > most;
        let middle = near.clone().filter(|&y| has_ink(y)).min_by_key(|row| row.abs_diff(y))?;
        let top = middle - (self.rows.start..middle).rev().take_while(|&y| has_ink(y)).count();
        let bottom = middle + (middle..self.rows.end).take_while(|&y| has_ink(y)).count();
        // It goes on beyond what is looked at.
        let is_cut = (top == self.rows.start && top > 0) || (bottom == self.rows.end && bottom < self.screen.height());
        (!is_cut).then_some(top..bottom)
    }

    /// Follows the line to one side.
    fn extend(&self, line: &mut Line, core: &Range<usize>, columns: impl Iterator<Item = usize>) {
        let mut gap = 0;
        for x in columns {
            match self.column(x, core) {
                Column::Text(top, bottom) => {
                    line.left = line.left.min(x);
                    line.right = line.right.max(x + 1);
                    line.top = line.top.min(top);
                    line.bottom = line.bottom.max(bottom);
                    gap = 0;
                }
                Column::Blank | Column::Foreign => gap += 1,
                Column::Wall => break,
            }
            if gap > 2 * line.height() {
                break;
            }
        }
    }

    fn column(&self, x: usize, core: &Range<usize>) -> Column {
        if !core.clone().any(|y| self.is_ink(x, y)) {
            return Column::Blank;
        }
        // Ascenders and descenders are always shorter than the letters without them.
        let limit = core.len() * 4 / 5;
        let room_above = limit.min(core.start);
        let room_below = limit.min(self.screen.height() - core.end);
        let above = (core.start - room_above..core.start).rev().take_while(|&y| self.is_ink(x, y)).count();
        let below = (core.end..core.end + room_below).take_while(|&y| self.is_ink(x, y)).count();
        if above > 0 && above == room_above && below > 0 && below == room_below {
            Column::Wall
        } else if above.max(below) == limit {
            Column::Foreign
        } else {
            Column::Text(core.start - above, core.end + below)
        }
    }

    /// How many rows further accents, dots or an underline reach: something thin, a small gap away from the line and
    /// from whatever comes next.
    fn marks(&self, rows: impl Iterator<Item = usize>, line: &Line) -> usize {
        let (mut gap, mut mark) = (0, 0);
        for y in rows {
            if self.count(&(line.left..line.right), y) > 0 {
                mark += 1;
            } else if mark > 0 {
                break;
            } else {
                gap += 1;
            }
            if gap * 4 > line.height() || mark * 3 > line.height() {
                return 0;
            }
        }
        if mark > 0 { gap + mark } else { 0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WHITE: Pixel = [255; 4];
    const BLACK: Pixel = [20, 20, 20, 255];
    const BLUE: Pixel = [255, 122, 0, 255];

    /// A drawn page. Positions and lengths are points.
    struct Paper {
        pixels: Vec<Pixel>,
        width: usize,
        height: usize,
        scale: usize,
    }

    impl Paper {
        fn new(width: usize, height: usize, scale: usize, color: Pixel) -> Self {
            Self { pixels: vec![color; width * height * scale * scale], width, height, scale }
        }

        fn fill(&mut self, [x, y, width, height]: [usize; 4], color: Pixel) {
            let (scale, stride) = (self.scale, self.width * self.scale);
            for row in self.pixels.chunks_exact_mut(stride).skip(y * scale).take(height * scale) {
                row[x * scale..(x + width) * scale].fill(color);
            }
        }

        /// Letters 5 wide and 7 high on a baseline, 2 apart. Every fifth goes up 4 more, and another fifth down 3.
        /// After five of them comes a gap of 4 more. Returns where the last one ends.
        fn latin(&mut self, x: usize, baseline: usize, count: usize, color: Pixel) -> usize {
            let place = |letter: usize| x + letter * 7 + letter / 5 * 4;
            for letter in 0..count {
                let (x, top) = (place(letter), baseline - 7);
                self.fill([x, top, 5, 1], color);
                self.fill([x, baseline - 1, 5, 1], color);
                self.fill([x, top, 1, 7], color);
                self.fill([x + 4, top, 1, 7], color);
                match letter % 5 {
                    0 => self.fill([x, top - 4, 1, 4], color),
                    2 => self.fill([x + 4, baseline, 1, 3], color),
                    _ => {}
                }
            }
            place(count - 1) + 5
        }

        /// Signs 12 wide and high, 1 apart, some of which are nothing but three strokes.
        fn chinese(&mut self, x: usize, top: usize, count: usize, color: Pixel) -> usize {
            for sign in 0..count {
                let x = x + sign * 13;
                for y in [0, 5, 11] {
                    self.fill([x, top + y, 12, 1], color);
                }
                if sign % 3 != 1 {
                    self.fill([x, top, 1, 12], color);
                    self.fill([x + 5, top, 1, 12], color);
                    self.fill([x + 11, top, 1, 12], color);
                }
            }
            x + count * 13 - 1
        }

        fn line(&self, x: usize, y: usize) -> Option<[usize; 4]> {
            let stride = self.width * self.scale;
            let image = Image::new(self.pixels.as_flattened(), stride, self.height * self.scale, stride * 4).unwrap();
            let middle = self.scale / 2;
            let rect = text_line_at(&image, self.scale as f64, x * self.scale + middle, y * self.scale + middle)?;
            Some([rect.x, rect.y, rect.width, rect.height].map(|pixels| {
                assert!((pixels as usize).is_multiple_of(self.scale), "{rect:?}");
                pixels as usize / self.scale
            }))
        }
    }

    fn at_both_scales(check: impl Fn(usize)) {
        check(1);
        check(2);
    }

    #[test]
    fn finds_a_line_of_letters() {
        at_both_scales(|scale| {
            for (background, ink) in [(WHITE, BLACK), (BLACK, WHITE), (WHITE, [170, 170, 170, 255])] {
                let mut page = Paper::new(400, 120, scale, background);
                let end = page.latin(40, 60, 30, ink);
                let line = Some([40, 49, end - 40, 14]);
                assert_eq!(page.line(42, 55), line, "in the first letter");
                assert_eq!(page.line(150, 56), line);
                assert_eq!(page.line(76, 57), line, "between two words");
                assert_eq!(page.line(150, 47), line, "a little above");
                assert_eq!(page.line(end + 15, 57), line, "behind the last word");
                assert_eq!(page.line(150, 30), None);
                assert_eq!(page.line(150, 90), None);
            }
        });
    }

    #[test]
    fn keeps_lines_apart() {
        at_both_scales(|scale| {
            // The second pair of lines is so close that the letters touch.
            for pitch in [20, 14] {
                let mut page = Paper::new(300, 160, scale, WHITE);
                let end = page.latin(20, 50, 25, BLACK);
                page.latin(20, 50 + pitch, 25, BLACK);
                page.latin(20, 50 + 2 * pitch, 25, BLACK);
                assert_eq!(page.line(100, 46), Some([20, 39, end - 20, 14]), "first of {pitch}");
                assert_eq!(page.line(100, 46 + pitch), Some([20, 39 + pitch, end - 20, 14]), "second of {pitch}");
            }
        });
    }

    #[test]
    fn finds_a_line_of_chinese() {
        at_both_scales(|scale| {
            let mut page = Paper::new(400, 120, scale, BLACK);
            let end = page.chinese(30, 40, 20, WHITE);
            page.chinese(30, 58, 20, WHITE);
            let line = Some([30, 40, end - 30, 12]);
            for x in [31, 48, 100, end - 3] {
                assert_eq!(page.line(x, 43), line, "at {x}");
            }
            assert_eq!(page.line(200, 60), Some([30, 58, end - 30, 12]));
        });
    }

    #[test]
    fn takes_in_dots_and_an_underline() {
        at_both_scales(|scale| {
            let mut page = Paper::new(300, 100, scale, WHITE);
            // Like "nnnnn", with a dot above one of them and a line below all.
            for letter in 0..5 {
                page.fill([20 + letter * 7, 40, 1, 8], BLUE);
                page.fill([24 + letter * 7, 40, 1, 8], BLUE);
                page.fill([20 + letter * 7, 40, 5, 1], BLUE);
            }
            page.fill([34, 37, 1, 1], BLUE);
            page.fill([20, 49, 33, 1], BLUE);
            assert_eq!(page.line(36, 44), Some([20, 37, 33, 13]));
        });
    }

    #[test]
    fn a_wide_gap_ends_the_line() {
        at_both_scales(|scale| {
            let mut page = Paper::new(400, 100, scale, WHITE);
            let end = page.latin(20, 50, 10, BLACK);
            let next = end + 45;
            let last = page.latin(next, 50, 10, BLACK);
            assert_eq!(page.line(30, 46), Some([20, 39, end - 20, 14]));
            assert_eq!(page.line(next + 10, 46), Some([next, 39, last - next, 14]));
        });
    }

    #[test]
    fn stays_on_its_button_and_inside_of_a_border() {
        at_both_scales(|scale| {
            let mut page = Paper::new(400, 200, scale, WHITE);
            page.fill([40, 30, 140, 26], BLUE);
            let end = page.latin(60, 47, 14, WHITE);
            assert_eq!(page.line(100, 44), Some([60, 36, end - 60, 14]));

            page.fill([40, 100, 200, 24], [200, 200, 200, 255]);
            page.fill([41, 101, 198, 22], WHITE);
            let end = page.latin(47, 116, 14, BLACK);
            for x in [44, 60, 120] {
                assert_eq!(page.line(x, 112), Some([47, 105, end - 47, 14]), "at {x}");
            }
        });
    }

    #[test]
    fn finds_nothing_where_there_is_no_text() {
        at_both_scales(|scale| {
            let mut page = Paper::new(300, 200, scale, WHITE);
            page.fill([20, 40, 200, 1], BLACK);
            page.fill([20, 80, 30, 30], BLUE);
            assert_eq!(page.line(100, 40), None, "a line that separates");
            assert_eq!(page.line(35, 95), None, "a surface");
            assert_eq!(page.line(150, 150), None, "nothing at all");

            let mut random = 1_u32;
            for pixel in &mut page.pixels {
                random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let [_, blue, green, red] = random.to_le_bytes();
                *pixel = [blue, green, red, 255];
            }
            assert_eq!(page.line(150, 100), None, "a photo");
        });
    }

    #[test]
    fn rejects_impossible_places() {
        let page = Paper::new(20, 20, 1, WHITE);
        let image = Image::new(page.pixels.as_flattened(), 20, 20, 80).unwrap();
        assert_eq!(text_line_at(&image, 1.0, 20, 0), None);
        assert_eq!(text_line_at(&image, 1.0, 0, 20), None);
        for scale in [0.0, -1.0, 100.0, f64::NAN] {
            assert_eq!(text_line_at(&image, scale, 5, 5), None);
        }
    }
}
