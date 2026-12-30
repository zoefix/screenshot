//! Draws a picture with the colors of a palette.
//!
//! What a pixel becomes depends on nothing but its color, its place and, as far as differences are tolerated, on the
//! pixels to its left and above. So a color that comes back looks like it did before, and all cores can draw at once.

use std::sync::{Mutex, PoisonError};

use screenshot_image::{Pixel, parallel};

use super::around::GRAIN;
use super::color::{Lab, Rgb, distance, lab, pack};
use super::histogram::Histogram;
use super::palette::{Mixture, Palette, rank};
use super::survey::{Change, View};
use crate::EncodeError;
use crate::animation::area::{Bounds, room};

/// A flag of a cell: the pixel has its color already, so it can be left out as well.
pub(in crate::animation) const STAYS: u16 = 0x100;

/// Another one: leaving it out is better, unless the other way gives a longer string.
pub(in crate::animation) const LEAVE_OUT: u16 = 0x200;

/// Rows that are drawn one after the other. Always the same, so that the result is, too.
const BAND: usize = 32;

/// Pixels that are worth a thread.
const SHARE: usize = 1 << 15;

/// Colors that are remembered, as a power of two.
const MEMORY_BITS: u32 = 11;

/// What has to be written to get from one picture to the next.
pub(in crate::animation) struct Drawing {
    /// For every pixel of the area: the index of its color, or the transparent one, and flags.
    pub cells: Vec<u16>,
    pub found: Found,
}

/// What a drawing is made of.
pub(in crate::animation) struct Found {
    /// Around all pixels that get another color.
    pub bounds: Bounds,
    /// The colors they get.
    pub colors: [bool; 256],
    /// About how many times the color changes along the rows, which is how hard it is to compress.
    pub runs: usize,
}

/// Draws the area of a view on what is `shown`.
pub(in crate::animation) fn draw(
    view: &View<'_>,
    palette: &Palette,
    histogram: &Histogram,
    shown: &mut [Pixel],
) -> Result<Drawing, EncodeError> {
    let (width, area) = (view.picture.width(), view.area);
    let mut cells = room(area.size(), u16::from(palette.transparent()))?;
    let found = Mutex::new(Found::nothing());
    let shared = &found;
    let rows = shown[area.y * width..area.bottom() * width].chunks_mut(BAND * width);
    let bands = rows.zip(cells.chunks_mut(BAND * area.width)).enumerate();
    parallel::for_each(parallel::workers(area.size(), SHARE), bands, || {
        let mut painter = Painter::new(view, palette, histogram);
        move |(band, (shown, cells)): (usize, (&mut [Pixel], &mut [u16]))| {
            let found = painter.draw(area.y + band * BAND, shown, cells);
            shared.lock().unwrap_or_else(PoisonError::into_inner).join(&found);
        }
    });
    let found = found.into_inner().unwrap_or_else(PoisonError::into_inner);
    Ok(Drawing { cells, found })
}

impl Found {
    fn nothing() -> Self {
        Self { bounds: Bounds::NOTHING, colors: [false; 256], runs: 0 }
    }

    fn join(&mut self, other: &Self) {
        self.bounds.join(other.bounds);
        self.runs += other.runs;
        for (color, other) in self.colors.iter_mut().zip(other.colors) {
            *color |= other;
        }
    }
}

struct Painter<'a> {
    view: &'a View<'a>,
    palette: &'a Palette,
    histogram: &'a Histogram,
    /// Colors that have been looked up, each at the place that follows from its value.
    memory: Vec<Known>,
    /// The last pixel that stays, and its place in the palette.
    last: (Pixel, Option<u8>),
}

/// What there is to know about a color.
#[derive(Clone)]
struct Known {
    /// The packed color, or `NOBODY`.
    color: u32,
    lab: Lab,
    /// The closest color of the palette, and the square of its distance.
    nearest: u8,
    error: u32,
    /// The square of the distance to the closest color of a flat area.
    flat_error: u32,
    /// What it becomes in text and at edges, if there is a frequent color nearby.
    frequent: Option<u8>,
    is_soft: bool,
    /// Only if it has been needed.
    mixture: Option<Mixture>,
}

/// No packed color has the high bits.
const NOBODY: u32 = u32::MAX;

impl<'a> Painter<'a> {
    fn new(view: &'a View<'a>, palette: &'a Palette, histogram: &'a Histogram) -> Self {
        let unknown = Known {
            color: NOBODY,
            lab: [0; 3],
            nearest: 0,
            error: 0,
            flat_error: 0,
            frequent: None,
            is_soft: false,
            mixture: None,
        };
        Self { view, palette, histogram, memory: vec![unknown; 1 << MEMORY_BITS], last: ([0; 4], None) }
    }

    /// Draws some rows from `top` on. The rows of `shown` are those of the picture, `cells` are those of the area.
    fn draw(&mut self, top: usize, shown: &mut [Pixel], cells: &mut [u16]) -> Found {
        let (view, area) = (self.view, self.view.area);
        let transparent = u16::from(self.palette.transparent());
        let mut found = Found::nothing();
        let mut changes = Vec::with_capacity(area.width);
        for (index, shown) in shown.chunks_mut(view.picture.width()).enumerate() {
            let y = top + index;
            view.changes(y, shown, &mut changes);
            let (done, rest) = cells.split_at_mut(index * area.width);
            let above = &done[done.len().saturating_sub(area.width)..];
            let (mut left, mut columns) = (None, None);
            let row = rest.iter_mut().zip(&mut shown[area.x..area.right()]).zip(&changes).enumerate();
            for (column, ((cell, shown), change)) in row {
                let x = area.x + column;
                let Some(change) = change else {
                    left = self.place(*shown);
                    if let Some(index) = left {
                        *cell = STAYS | u16::from(index);
                    }
                    continue;
                };
                let above = above.get(column).filter(|cell| **cell != transparent).map(|cell| *cell as u8);
                let index = self.choose(change, rank(x, y), [left, above]);
                left = Some(index);
                let [red, green, blue] = self.palette.colors()[usize::from(index)];
                let color = [blue, green, red, u8::MAX];
                if color == *shown {
                    *cell = STAYS | u16::from(index);
                    continue;
                }
                *shown = color;
                *cell = u16::from(index);
                found.colors[usize::from(index)] = true;
                let (first, _) = columns.unwrap_or((x, x));
                columns = Some((first, x + 1));
            }
            if let Some((first, end)) = columns {
                found.bounds.add(y, first..end);
            }
        }
        found.runs = prefer(cells, transparent);
        found
    }

    /// The color of the palette for a pixel. `neighbours` are the colors that others next to it have got.
    fn choose(&mut self, change: &Change, rank: usize, neighbours: [Option<u8>; 2]) -> u8 {
        let (palette, limits) = (self.palette, &self.view.limits);
        let known = self.look_up(change.color);
        let goal = known.lab;
        if known.error == 0 {
            return known.nearest;
        }
        // Takes away what compression has left in text and around it.
        if let Some(frequent) = known.frequent.filter(|_| change.is_sharp()) {
            return frequent;
        }
        let is_mixed = if change.is_smooth() {
            // What is close to a flat color is not a gradient, but an area that compression has left uneven.
            known.is_soft && known.error > limits.dither && known.flat_error > limits.smooth
        } else {
            change.contrast <= GRAIN && known.error > limits.grain
        };
        if is_mixed {
            return known.mixture.get_or_insert_with(|| palette.mixture(goal, limits.shades))[rank];
        }
        if change.is_smooth() || limits.busy == 0 {
            return known.nearest;
        }
        // The same color once more makes the file smaller.
        let is_close = |index: &u8| distance(palette.lab(*index), goal) <= 2 * limits.busy;
        neighbours.into_iter().flatten().find(is_close).unwrap_or(known.nearest)
    }

    fn look_up(&mut self, color: Rgb) -> &mut Known {
        let key = pack(color);
        let known = &mut self.memory[(key.wrapping_mul(0x9E37_79B1) >> (u32::BITS - MEMORY_BITS)) as usize];
        if known.color != key {
            let lab = lab(color);
            let (nearest, error) = match self.palette.find(color) {
                Some(index) => (index, 0),
                None => self.palette.nearest(lab),
            };
            let flat_error = self.palette.distance_to_flat(lab);
            let frequent = self.palette.most_frequent(lab, self.view.limits.busy);
            let is_soft = self.histogram.is_soft(color);
            *known = Known { color: key, lab, nearest, error, flat_error, frequent, is_soft, mixture: None };
        }
        known
    }

    /// Where the color of a pixel that stays is in the palette, if it is there.
    fn place(&mut self, shown: Pixel) -> Option<u8> {
        if self.last.0 != shown {
            let [blue, green, red, alpha] = shown;
            let place = if alpha == 0 { None } else { self.palette.find([red, green, blue]) };
            self.last = (shown, place);
        }
        self.last.1
    }
}

/// Decides whether pixels that stay are better left out or written with the color they have, by which of the two makes
/// longer runs. Returns how many runs there are.
fn prefer(cells: &mut [u16], transparent: u16) -> usize {
    let (mut left_out, mut written) = (0, 0);
    let mut last = (transparent, transparent);
    for &cell in cells.iter() {
        let index = cell % STAYS;
        let next = (if cell < STAYS { index } else { transparent }, index);
        left_out += usize::from(next.0 != last.0);
        written += usize::from(next.1 != last.1);
        last = next;
    }
    if left_out <= written {
        cells.iter_mut().filter(|cell| **cell >= STAYS).for_each(|cell| *cell |= LEAVE_OUT);
    }
    left_out.min(written)
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use screenshot_image::Image;

    use super::*;
    use crate::animation::area::Area;
    use crate::animation::colors::{Limits, Survey};

    const WIDTH: usize = 64;
    const HEIGHT: usize = 70;
    const NOTHING: Pixel = [0; 4];

    fn pixels(color: impl Fn(usize, usize) -> [u8; 3]) -> Vec<Pixel> {
        (0..WIDTH * HEIGHT)
            .map(|index| {
                let [red, green, blue] = color(index % WIDTH, index / WIDTH);
                [blue, green, red, 255]
            })
            .collect()
    }

    /// Without colors of flat areas.
    fn palette(colors: impl IntoIterator<Item = Rgb>) -> Palette {
        Palette::new(colors.into_iter().collect(), 0)
    }

    /// Draws a picture over the one before with some colors, and changes what is shown.
    fn drawn(after: &[Pixel], before: &[Pixel], shown: &mut [Pixel], palette: &Palette, quality: f64) -> Drawing {
        let picture = Image::new(after.as_flattened(), WIDTH, HEIGHT, WIDTH * 4).unwrap();
        let view = View { picture, before, area: Area::whole(WIDTH, HEIGHT), limits: Limits::new(quality) };
        let survey = Survey::new(&view, shown);
        draw(&view, palette, &survey.histogram, shown).unwrap()
    }

    fn drawn_first(picture: &[Pixel], palette: &Palette, quality: f64) -> (Drawing, Vec<Pixel>) {
        let nothing = vec![NOTHING; picture.len()];
        let mut shown = nothing.clone();
        let drawing = drawn(picture, &nothing, &mut shown, palette, quality);
        (drawing, shown)
    }

    /// How many pixels get another color, when every color that is shown is in the palette.
    fn changes(drawing: &Drawing) -> usize {
        drawing.cells.iter().filter(|cell| **cell < STAYS).count()
    }

    #[test]
    fn text_keeps_its_edges_and_areas_their_colors() {
        let picture = pixels(|x, y| match (x % 8, y % 10) {
            (2, 1..8) => [20, 20, 20],
            (3, 1..8) => [130, 130, 130],
            _ => [250, 250, 250],
        });
        let (drawing, shown) = drawn_first(&picture, &palette([[250; 3], [20; 3], [128; 3]]), 1.0);
        assert_eq!(drawing.found.bounds.area(), Some(Area::whole(WIDTH, HEIGHT)));
        for (shown, pixel) in shown.iter().zip(&picture) {
            let expected = if pixel[0] == 130 { 128 } else { pixel[0] };
            assert_eq!(*shown, [expected, expected, expected, 255], "nothing is dithered");
        }
    }

    #[test]
    fn gradients_have_the_right_color_on_average() {
        let picture = pixels(|x, y| [(100 + x / 2) as u8, (100 + y / 3) as u8, 120]);
        let colors = (0..4).flat_map(|red| (0..3).map(move |green| [98 + red * 12, 99 + green * 13, 120]));
        let (_, shown) = drawn_first(&picture, &palette(colors), 1.0);
        for tile in 0..(WIDTH / 8) * (HEIGHT / 8) {
            let (left, top) = (tile % (WIDTH / 8) * 8, tile / (WIDTH / 8) * 8);
            let average = |pixels: &[Pixel], channel: usize| {
                let sum: usize = (0..64)
                    .map(|index| usize::from(pixels[(top + index / 8) * WIDTH + left + index % 8][channel]))
                    .sum();
                sum as f64 / 64.0
            };
            for channel in [1, 2] {
                let (goal, reached) = (average(&picture, channel), average(&shown, channel));
                assert!((goal - reached).abs() < 1.7, "{goal} became {reached} at {left}, {top}");
            }
        }
    }

    #[test]
    fn what_stays_the_same_is_never_touched() {
        let palette = palette((0..16).map(|index| [index * 16, 100, 100]));
        let gradient = |x: usize, y: usize| [(x * 3 + y / 9) as u8, 100, 100];
        let before = pixels(gradient);
        let (_, mut shown) = drawn_first(&before, &palette, 1.0);
        let first = shown.clone();

        // A box appears on the gradient.
        let inside = |x: usize, y: usize| (10..30).contains(&x) && (20..50).contains(&y);
        let after = pixels(|x, y| if inside(x, y) { [240, 100, 100] } else { gradient(x, y) });
        let drawing = drawn(&after, &before, &mut shown, &palette, 1.0);
        assert_eq!(drawing.found.bounds.area(), Some(Area { x: 10, y: 20, width: 20, height: 30 }));
        for (index, (shown, first)) in shown.iter().zip(&first).enumerate() {
            let is_inside = inside(index % WIDTH, index / WIDTH);
            assert_eq!(*shown, if is_inside { [100, 100, 240, 255] } else { *first });
            assert_eq!(drawing.cells[index] < STAYS, is_inside);
        }

        // It goes away again, and everything looks as before.
        let back = drawn(&before, &after, &mut shown, &palette, 1.0);
        assert_eq!(changes(&back), 20 * 30);
        assert!(shown == first);
    }

    #[test]
    fn small_differences_are_tolerated_only_below_the_best_quality() {
        let is_ink = |x: usize, y: usize| (x + y).is_multiple_of(9);
        let before = pixels(|x, y| if is_ink(x, y) { [60, 60, 60] } else { [200, 200, 200] });
        let after = pixels(|x, y| if is_ink(x, y) { [62, 61, 60] } else { [201, 200, 200] });
        let palette = palette([[60; 3], [200; 3], [62, 61, 60], [201, 200, 200]]);
        for (quality, count) in [(1.0, WIDTH * HEIGHT), (0.5, 0)] {
            let (_, mut shown) = drawn_first(&before, &palette, quality);
            assert_eq!(changes(&drawn(&after, &before, &mut shown, &palette, quality)), count);
        }
    }

    #[test]
    fn what_compression_leaves_in_flat_areas_disappears_below_the_best_quality() {
        // Paper that is not quite even, and has faint shadows around the ink.
        let picture = pixels(|x, y| match x % 16 {
            7 => [40, 40, 44],
            6 | 8 => [246 + (y % 5) as u8, 249, 248],
            _ => [252 + ((x * 3 + y * 5) % 3) as u8, 253, 253],
        });
        let palette = Palette::new(vec![[253; 3], [40, 40, 44], [247, 248, 248], [251, 253, 252]], 2);
        let colors = |quality: f64| {
            let (_, shown) = drawn_first(&picture, &palette, quality);
            shown.into_iter().collect::<HashSet<_>>()
        };
        assert_eq!(colors(0.8), HashSet::from([[253, 253, 253, 255], [44, 40, 40, 255]]));
        assert_eq!(colors(1.0).len(), 3);
    }

    #[test]
    fn grain_becomes_calmer_below_the_best_quality() {
        let grain = |x: usize, y: usize| ((x * x * 31 + y * y * 17 + x * y * 7) % 13) as u8;
        let picture = pixels(|x, y| [120 + grain(x, y); 3]);
        // Never exactly the same color, as usual in a photo.
        let palette = palette((0..7).map(|index| [121 + index * 2, 120 + index * 2, 120 + index * 2]));
        let runs = |quality: f64| drawn_first(&picture, &palette, quality).0.found.runs;
        assert!(runs(0.5) * 3 < runs(1.0), "{} and {}", runs(0.5), runs(1.0));
        let (_, shown) = drawn_first(&picture, &palette, 0.5);
        assert!(shown.iter().zip(&picture).all(|(shown, pixel)| shown[0].abs_diff(pixel[0]) <= 12));
    }

    #[test]
    fn prefers_whatever_makes_longer_runs() {
        // Pixels that stay between others of the same color, as in a page that scrolls.
        let mut page = [3, STAYS | 3, STAYS | 3, 3, 3, STAYS | 3, 1, STAYS | 3];
        assert_eq!(prefer(&mut page, 9), 3);
        assert!(page.iter().all(|cell| *cell < LEAVE_OUT));
        // Pixels that stay in a photo.
        let mut photo = [STAYS | 1, STAYS | 2, STAYS | 3, 4, STAYS | 5, 9];
        assert_eq!(prefer(&mut photo, 9), 2);
        assert_eq!(photo, [0x301, 0x302, 0x303, 4, 0x305, 9]);
    }
}
