//! Blocks that look alike and belong together: the entries of a menu, the cells of a table, the titles of cards. No
//! measurement is exact, but a page on which such neighbors differ just a little looks restless.

use crate::colors;
use crate::measured::MeasuredBlock;
use crate::style::usual_weight;

/// Gives each of them the size, the weight and the edges that most of its relatives have. Returns a number for each,
/// which is the same for all of a family.
pub(crate) fn unite(blocks: &mut [MeasuredBlock]) -> Vec<usize> {
    let measured = blocks.to_vec();
    for (block, own) in blocks.iter_mut().zip(&measured) {
        let relatives: Vec<&MeasuredBlock> = measured.iter().filter(|other| are_related(own, other)).collect();
        let near = 0.12 * own.style.size + 0.5;
        block.style.size = most_common(relatives.iter().map(|other| other.style.size));
        block.style.weight = usual_weight(middle(relatives.iter().map(|other| other.style.weight)));
        let begins = relatives.iter().filter(|other| is_column(own, other)).map(|other| other.area.left);
        block.area.left = middle(begins.filter(|left| (left - own.area.left).abs() <= near));
        let middles = relatives.iter().filter(|other| is_row(own, other)).map(|other| other.middle);
        block.middle = middle(middles.filter(|middle| (middle - own.middle).abs() <= near));
    }

    let mut families: Vec<usize> = (0..blocks.len()).collect();
    for index in 0..blocks.len() {
        for other in 0..index {
            let (style, another) = (&blocks[index].style, &blocks[other].style);
            let is_same = style.size == another.size && style.weight == another.weight;
            if is_same && are_related(&measured[index], &measured[other]) {
                let (one, another) = (head(&families, index), head(&families, other));
                families[one.max(another)] = one.min(another);
            }
        }
    }
    (0..blocks.len()).map(|index| head(&families, index)).collect()
}

/// The first one of a family.
fn head(families: &[usize], mut index: usize) -> usize {
    while families[index] != index {
        index = families[index];
    }
    index
}

/// A block is its own relative.
fn are_related(one: &MeasuredBlock, other: &MeasuredBlock) -> bool {
    let (style, another) = (&one.style, &other.style);
    style.size.max(another.size) <= 1.09 * style.size.min(another.size)
        && (style.weight - another.weight).abs() <= 130.0
        && style.is_monospaced == another.is_monospaced
        && one.is_vertical == other.is_vertical
        && colors::is_alike(style.color, another.color)
        && (is_row(one, other) || is_column(one, other))
}

fn is_row(one: &MeasuredBlock, other: &MeasuredBlock) -> bool {
    let common = one.area.bottom.min(other.area.bottom) - one.area.top.max(other.area.top);
    2.0 * common > one.area.height().min(other.area.height())
}

fn is_column(one: &MeasuredBlock, other: &MeasuredBlock) -> bool {
    let (slack, area, neighbor) = (0.2 * one.style.size + 1.0, one.area, other.area);
    (area.left - neighbor.left).abs() <= slack
        || (area.middle_x() - neighbor.middle_x()).abs() <= slack
        || (area.right - neighbor.right).abs() <= slack
}

/// Of several that are there equally often, the one in the middle. There is at least one.
fn most_common(values: impl Iterator<Item = f64>) -> f64 {
    let sorted = sorted(values);
    let middle = sorted[sorted.len() / 2];
    let (mut best, mut most) = (middle, 0);
    for alike in sorted.chunk_by(|one, other| one == other) {
        let is_closer = (alike[0] - middle).abs() < (best - middle).abs();
        if alike.len() > most || (alike.len() == most && is_closer) {
            (best, most) = (alike[0], alike.len());
        }
    }
    best
}

/// The one in the middle of at least one.
pub(crate) fn middle(values: impl Iterator<Item = f64>) -> f64 {
    let sorted = sorted(values);
    sorted[sorted.len() / 2]
}

fn sorted(values: impl Iterator<Item = f64>) -> Vec<f64> {
    let mut sorted: Vec<f64> = values.collect();
    sorted.sort_unstable_by(f64::total_cmp);
    sorted
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::Frame;
    use crate::style::BlockStyle;

    fn block(left: f64, top: f64, size: f64, weight: f64) -> MeasuredBlock {
        let area = Frame::new(left, top, 80.0, 1.2 * size);
        let style = BlockStyle { weight, ..BlockStyle::new(size) };
        MeasuredBlock { style, lines: vec![area], area, middle: area.middle_y(), is_vertical: false }
    }

    fn sizes(blocks: &[MeasuredBlock]) -> Vec<f64> {
        blocks.iter().map(|block| block.style.size).collect()
    }

    #[test]
    fn the_entries_of_a_menu_become_alike() {
        let sizes_before = [13.0, 13.5, 13.0, 12.5, 13.0];
        let entry = |(index, size): (usize, f64)| {
            let index = index as f64;
            block(20.0 + index % 2.0, index * 24.0, size, 380.0 + index * 30.0)
        };
        let mut menu: Vec<MeasuredBlock> = sizes_before.into_iter().enumerate().map(entry).collect();
        let families = unite(&mut menu);
        assert_eq!(families, [0; 5]);
        assert_eq!(sizes(&menu), [13.0; 5]);
        assert!(menu.iter().all(|block| block.style.weight == 400.0 && block.area.left == 20.0));
        let ends: Vec<f64> = menu.iter().map(|block| block.area.right).collect();
        assert_eq!(ends, [100.0, 101.0, 100.0, 101.0, 100.0]);
    }

    #[test]
    fn what_looks_different_stays_apart() {
        // A title, the text below it in the same color, and a note in gray.
        let gray = BlockStyle { color: 0x8E8E93, ..BlockStyle::new(13.0) };
        let mut card = [
            block(20.0, 0.0, 17.0, 600.0),
            block(20.0, 30.0, 13.0, 400.0),
            MeasuredBlock { style: gray, ..block(20.0, 52.0, 13.0, 400.0) },
            block(20.0, 74.0, 11.5, 400.0),
        ];
        assert_eq!(unite(&mut card), [0, 1, 2, 3]);
        assert_eq!(sizes(&card), [17.0, 13.0, 13.0, 11.5]);
    }

    #[test]
    fn neighbors_in_a_row_stand_on_one_line() {
        let place = |(index, top): (usize, f64)| block(index as f64 * 100.0, top, 13.0, 400.0);
        let mut row: Vec<MeasuredBlock> = [10.0, 10.4, 10.2].into_iter().enumerate().map(place).collect();
        unite(&mut row);
        assert!(row.iter().all(|block| block.middle == row[0].middle));
    }

    #[test]
    fn most_of_them_decide() {
        assert_eq!(most_common([12.0, 13.0, 13.0, 14.0].into_iter()), 13.0);
        assert_eq!(most_common([12.0].into_iter()), 12.0);
        assert_eq!(most_common([11.0, 11.0, 12.0, 14.0, 14.0].into_iter()), 11.0);
        assert_eq!(middle([3.0, 1.0, 2.0].into_iter()), 2.0);
    }
}
