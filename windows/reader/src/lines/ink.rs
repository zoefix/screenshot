//! Where nothing is written in a line.

use crate::pixels::Pixels;

/// A column with less than this share of the strongest contrast in the line is as good as empty. Smoothed letters fade
/// out into the columns beside them.
const QUIET: f32 = 0.2;

/// Knows the empty columns of a line.
pub struct Ink {
    is_empty: Vec<bool>,
}

impl Ink {
    pub fn of(strip: &Pixels<'_>) -> Self {
        // Further up there may be parts of the line above, and further down an underline.
        let rows = strip.height / 8..(3 * strip.height).div_ceil(4);
        let ground = ground(rows.clone().flat_map(|y| strip.row(y).chunks_exact(4)));
        let mut contrasts = vec![0; strip.width];
        for y in rows {
            for (contrast, pixel) in contrasts.iter_mut().zip(strip.row(y).chunks_exact(4)) {
                let own = pixel.iter().zip(ground).map(|(&color, ground)| color.abs_diff(ground)).max();
                *contrast = own.unwrap_or(0).max(*contrast);
            }
        }
        let strongest = f32::from(contrasts.iter().copied().max().unwrap_or(0));
        Self { is_empty: contrasts.iter().map(|&contrast| f32::from(contrast) <= QUIET * strongest).collect() }
    }

    /// Where the line begins.
    pub fn first(&self) -> Option<f32> {
        self.is_empty.iter().position(|is_empty| !is_empty).map(|column| column as f32)
    }

    /// Where it ends.
    pub fn last(&self) -> Option<f32> {
        self.is_empty.iter().rposition(|is_empty| !is_empty).map(|column| (column + 1) as f32)
    }

    /// How many columns have something in them around a place, without any empty one in between.
    pub fn stretch(&self, at: f32) -> f32 {
        let (before, after) = self.is_empty.split_at((at as usize).min(self.is_empty.len()));
        let count = |columns: &mut dyn Iterator<Item = &bool>| columns.take_while(|is_empty| !**is_empty).count();
        (count(&mut before.iter().rev()) + count(&mut after.iter())) as f32
    }

    /// The widest stretch of empty columns between two places.
    pub fn gap(&self, from: f32, to: f32) -> Option<(f32, f32)> {
        let last = self.is_empty.len();
        let (from, to) = ((from.max(0.0) as usize).min(last), (to.max(0.0) as usize).min(last));
        let (mut best, mut start): (Option<(usize, usize)>, usize) = (None, from);
        for column in from..=to {
            if column < to && self.is_empty[column] {
                continue;
            }
            if column > start && best.is_none_or(|(begin, end)| column - start > end - begin) {
                best = Some((start, column));
            }
            start = column + 1;
        }
        best.map(|(begin, end)| (begin as f32, end as f32))
    }
}

/// The color in the middle of all others, which is that behind the letters: they never cover half of a line.
fn ground<'a>(pixels: impl Iterator<Item = &'a [u8]>) -> [u8; 3] {
    let (mut counts, mut all) = ([[0_usize; 256]; 3], 0);
    for pixel in pixels {
        counts.iter_mut().zip(pixel).for_each(|(counts, &color)| counts[usize::from(color)] += 1);
        all += 1;
    }
    counts.map(|counts| {
        let mut covered = 0;
        let middle = counts.iter().position(|count| {
            covered += count;
            2 * covered >= all
        });
        middle.unwrap_or(0) as u8
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pixels::testing::drawn;

    #[test]
    fn finds_the_widest_gap() {
        let ink = Ink::of(&drawn(&[
            "##############", // The line above.
            "##..#...##....",
            "##..#...#.....",
            "##..#...##....",
            "##..#...#.....",
            "##..#...##....",
            "##############", // An underline.
            "..............",
        ]));
        assert_eq!(ink.gap(1.0, 9.0), Some((5.0, 8.0)));
        assert_eq!(ink.gap(1.0, 4.9), Some((2.0, 4.0)));
        assert_eq!(ink.gap(0.0, 2.0), None);
        assert_eq!(ink.gap(9.0, 99.0), Some((10.0, 14.0)));
        assert_eq!(ink.gap(6.5, 6.5), None);
        assert_eq!(ink.last(), Some(10.0));
        assert_eq!((ink.first(), ink.stretch(0.5), ink.stretch(9.0), ink.stretch(3.0)), (Some(0.0), 2.0, 2.0, 0.0));
    }

    #[test]
    fn an_even_line_is_empty() {
        assert_eq!(Ink::of(&drawn(&["....", "....", "....", "...."])).gap(0.0, 4.0), Some((0.0, 4.0)));
    }
}
