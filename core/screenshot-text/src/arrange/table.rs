//! Which cells of a table are below each other.

use super::CellPlace;
use super::group::Group;

/// From where to where something goes in the direction of the text.
type Extent = (f64, f64);

/// Tells every group in which row and in which column it is. For each row `rows` has what lies between its gaps, and
/// something may be missing in any of them.
pub(super) fn place(rows: &mut [Vec<Vec<Group>>], table: u32) {
    let extents: Vec<Vec<Extent>> = rows.iter().map(|row| row.iter().map(|part| extent(part)).collect()).collect();
    let columns = columns(&extents);
    // Where most places are empty, it is only by chance that things are below each other.
    let filled: usize = extents.iter().map(Vec::len).sum();
    let is_dense = 3 * filled >= 2 * rows.len() * columns.len();
    for (row, (parts, extents)) in rows.iter_mut().zip(&extents).enumerate() {
        let mut next = 0;
        for (part, &extent) in parts.iter_mut().zip(extents) {
            let column = if is_dense { nearest(&columns, extent).max(next) } else { next };
            next = column + 1;
            for group in part {
                group.cell = Some(CellPlace { table, row: row as u32, column: column as u32 });
            }
        }
    }
}

fn extent(groups: &[Group]) -> Extent {
    groups.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |all, group| (all.0.min(group.start), all.1.max(group.end)))
}

/// How much two extents have in common. Negative when there is something between them.
fn common(a: Extent, b: Extent) -> f64 {
    a.1.min(b.1) - a.0.max(b.0)
}

/// The columns of all rows, from the start of the line to its end.
fn columns(rows: &[Vec<Extent>]) -> Vec<Extent> {
    // The narrow ones come first: a title over several columns must not make one of them.
    let mut parts: Vec<Extent> = rows.iter().flatten().copied().collect();
    parts.sort_by(|a, b| (a.1 - a.0).total_cmp(&(b.1 - b.0)));
    let mut columns: Vec<Extent> = Vec::new();
    for part in parts {
        let mut touched = (0..columns.len()).filter(|&index| common(columns[index], part) > 0.0);
        match (touched.next(), touched.next()) {
            (None, _) => columns.push(part),
            (Some(index), None) => columns[index] = (columns[index].0.min(part.0), columns[index].1.max(part.1)),
            _ => {}
        }
    }
    columns.sort_by(|a, b| a.0.total_cmp(&b.0));

    // The title of a column may start on the left and its numbers end on the right, without anything in common.
    let mut index = 1;
    while index < columns.len() {
        let is_in = |row: &[Extent], column: usize| row.iter().any(|&part| nearest(&columns, part) == column);
        if rows.iter().any(|row| is_in(row, index - 1) && is_in(row, index)) {
            index += 1;
        } else {
            let end = columns.remove(index).1;
            columns[index - 1].1 = columns[index - 1].1.max(end);
        }
    }
    columns
}

/// The first column that has something in common with a part, or the one that is closest to it.
fn nearest(columns: &[Extent], part: Extent) -> usize {
    let touched = columns.iter().position(|&column| common(column, part) > 0.0);
    touched.unwrap_or_else(|| {
        let distances = columns.iter().enumerate().map(|(index, &column)| (index, -common(column, part)));
        distances.min_by(|a, b| a.1.total_cmp(&b.1)).map_or(0, |nearest| nearest.0)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_over_several_columns_makes_none_of_its_own() {
        let rows = [vec![(0.0, 40.0)], vec![(0.0, 8.0), (12.0, 20.0), (30.0, 34.0)], vec![(0.0, 5.0), (30.0, 38.0)]];
        assert_eq!(columns(&rows), [(0.0, 8.0), (12.0, 20.0), (30.0, 38.0)]);
        assert_eq!(nearest(&columns(&rows), (0.0, 40.0)), 0);
    }

    #[test]
    fn numbers_on_the_right_belong_to_their_title_on_the_left() {
        let rows = [vec![(0.0, 4.0), (12.0, 15.0)], vec![(0.0, 9.0), (19.0, 20.0)], vec![(0.0, 7.0), (17.0, 20.0)]];
        assert_eq!(columns(&rows), [(0.0, 9.0), (12.0, 20.0)]);
    }
}
