//! Large pictures are read in parts, because small text gets lost in them, and because it takes less memory.

use std::ops::Range;

use screenshot_reading::Area;

/// Parts have so many pixels in common with their neighbours, so that nothing is cut where they meet.
const OVERLAP: usize = 128;

#[derive(Debug, Clone, PartialEq)]
pub struct Tile {
    /// What of the picture it shows.
    pub area: Area,
    /// The columns and the rows of the picture that count. The rest belongs to a neighbour.
    pub own: (Range<usize>, Range<usize>),
}

/// Parts of the same size, with sides of up to `most` pixels. Each side is a multiple of `step`, unless the picture
/// itself is smaller.
pub fn tiles(width: usize, height: usize, most: usize, step: usize) -> Vec<Tile> {
    let columns = spans(width, most, step);
    let rows = spans(height, most, step);
    let mut tiles = Vec::with_capacity(columns.len() * rows.len());
    for (down, own_rows) in &rows {
        for (across, own_columns) in &columns {
            let area = Area {
                x: across.start as f32,
                y: down.start as f32,
                width: across.len() as f32,
                height: down.len() as f32,
            };
            tiles.push(Tile { area, own: (own_columns.clone(), own_rows.clone()) });
        }
    }
    tiles
}

/// Stretches of the same length that cover a side, each with the part of it that counts.
fn spans(length: usize, most: usize, step: usize) -> Vec<(Range<usize>, Range<usize>)> {
    if length <= most {
        return vec![(0..length, 0..length)];
    }
    let count = (length - OVERLAP).div_ceil(most - OVERLAP);
    let size = (length + (count - 1) * OVERLAP).div_ceil(count).next_multiple_of(step).min(most);
    let start = |index: usize| index * (length - size) / (count - 1);
    // In the middle of what two neighbours have in common.
    let cut = |index: usize| (start(index) + start(index - 1) + size) / 2;
    (0..count)
        .map(|index| {
            let from = if index == 0 { 0 } else { cut(index) };
            let to = if index + 1 == count { length } else { cut(index + 1) };
            (start(index)..start(index) + size, from..to)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_small_picture_is_one_part() {
        let tiles = tiles(1280, 30, 1280, 32);
        assert_eq!(tiles.len(), 1);
        assert_eq!(tiles[0].area, Area { x: 0.0, y: 0.0, width: 1280.0, height: 30.0 });
        assert_eq!(tiles[0].own, (0..1280, 0..30));
    }

    #[test]
    fn every_pixel_counts_once() {
        for length in [1281, 1300, 1920, 2432, 2433, 3840, 5120, 65_500] {
            let spans = spans(length, 1280, 32);
            let mut end = 0;
            for (shown, own) in &spans {
                assert!(own.start == end && shown.start <= own.start && own.end <= shown.end, "{length}: {spans:?}");
                assert!(shown.len() <= 1280 && shown.len().is_multiple_of(32) && shown.end <= length, "{length}");
                end = own.end;
            }
            assert_eq!(end, length);
            // Nothing that is as high as a line is cut by both neighbours.
            let common = spans.windows(2).map(|pair| pair[0].0.end - pair[1].0.start).min().unwrap();
            assert!(common >= 96, "{length}: {common}");
        }
    }

    #[test]
    fn rows_come_one_after_the_other() {
        let tiles = tiles(1920, 1400, 1280, 32);
        assert_eq!(tiles.len(), 4);
        assert!(tiles[0].area.y == tiles[1].area.y && tiles[1].area.x > 0.0 && tiles[2].area.x == 0.0);
    }
}
