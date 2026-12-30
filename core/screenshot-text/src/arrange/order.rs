//! The order in which people read: from top to bottom, columns of text one after the other, and tables row by row.

use super::group::Group;
use super::table;
use crate::letters;

/// The narrowest space between two columns, in font sizes.
const GUTTER: f64 = 0.8;

/// Deeper than any page is nested. Beyond it everything is read from top to bottom.
const DEPTH: usize = 24;

/// A stretch without text, from the start to the end of it.
type Gap = (f64, f64);

/// Brings groups into the order in which they are read. `body` is the font size of most of the text.
pub(super) fn ordered(groups: Vec<Group>, body: f64) -> Vec<Group> {
    let mut page = Page { gutter: GUTTER * body, tables: 0, read: Vec::with_capacity(groups.len()) };
    page.read(groups, 0);
    page.read
}

struct Page {
    gutter: f64,
    /// How many tables were found so far.
    tables: u32,
    /// What has been read so far.
    read: Vec<Group>,
}

impl Page {
    fn read(&mut self, groups: Vec<Group>, depth: usize) {
        if groups.len() < 2 || depth == DEPTH {
            return self.read_down(groups);
        }
        let mut columns = self.columns(groups);
        if columns.len() > 1 {
            return columns.into_iter().for_each(|column| self.read(column, depth + 1));
        }
        let mut rows = rows(columns.pop().unwrap_or_default());
        let mut first = 0;
        while first < rows.len() {
            let end = self.end_of_section(&rows, first);
            let section: Vec<Group> = rows[first..end].iter_mut().flat_map(std::mem::take).collect();
            if end - first == 1 {
                self.read_across(section, depth);
            } else {
                let mut columns = self.columns(section);
                if columns.len() > 1 {
                    columns.into_iter().for_each(|column| self.read(column, depth + 1));
                } else {
                    self.read_table(columns.pop().unwrap_or_default(), depth);
                }
            }
            first = end;
        }
    }

    fn read_down(&mut self, mut groups: Vec<Group>) {
        groups.sort_by(|a, b| a.core().0.total_cmp(&b.core().0).then(a.start.total_cmp(&b.start)));
        self.read.extend(groups);
    }

    fn read_across(&mut self, row: Vec<Group>, depth: usize) {
        let gaps = self.gaps(&row);
        if gaps.is_empty() {
            return self.read_down(row);
        }
        split(row, &gaps).into_iter().for_each(|cell| self.read(cell, depth + 1));
    }

    fn read_table(&mut self, groups: Vec<Group>, depth: usize) {
        let mut rows = rows(groups);
        let is_filled = |row: &Vec<Group>| !self.gaps(row).is_empty();
        let (first, last) = (rows.iter().position(is_filled), rows.iter().rposition(is_filled));
        if let (Some(first), Some(last)) = (first, last)
            && first < last
        {
            let table = &mut rows[first..=last];
            let parts = table.iter_mut().map(|row| {
                let gaps = self.gaps(row);
                split(std::mem::take(row), &gaps)
            });
            let mut parts: Vec<Vec<Vec<Group>>> = parts.collect();
            // A table inside of a cell is a part of that cell.
            if parts.iter().flatten().flatten().all(|group| group.cell.is_none()) {
                table::place(&mut parts, self.tables);
                self.tables += 1;
            }
            for (row, parts) in table.iter_mut().zip(parts) {
                row.extend(parts.into_iter().flatten());
            }
        }
        rows.into_iter().for_each(|row| self.read_across(row, depth));
    }

    /// Columns that have nothing to do with each other, or everything in one when there are none.
    fn columns(&self, groups: Vec<Group>) -> Vec<Vec<Group>> {
        let gaps = self.gaps(&groups);
        let mut columns: Vec<Vec<Group>> = Vec::new();
        for column in split(groups, &gaps) {
            match columns.last_mut() {
                Some(last) if !are_independent(last, &column) => last.extend(column),
                _ => columns.push(column),
            }
        }
        columns
    }

    /// The stretches wide enough to separate columns that none of the groups touches.
    fn gaps(&self, groups: &[Group]) -> Vec<Gap> {
        let mut extents: Vec<(f64, f64)> = groups.iter().map(|group| (group.start, group.end)).collect();
        extents.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut gaps = Vec::new();
        let mut end = f64::INFINITY;
        for (start, next) in extents {
            if start - end >= self.gutter {
                gaps.push((end, start));
            }
            end = if end == f64::INFINITY { next } else { end.max(next) };
        }
        gaps
    }

    /// Where the rows end that leave one of the gaps free that the first one has.
    fn end_of_section(&self, rows: &[Vec<Group>], first: usize) -> usize {
        let mut gaps = self.gaps(&rows[first]);
        let mut end = first + 1;
        while end < rows.len() && !gaps.is_empty() {
            for group in &rows[end] {
                gaps = gaps
                    .into_iter()
                    .flat_map(|(from, to)| [(from, to.min(group.start)), (from.max(group.end), to)])
                    .filter(|(from, to)| to - from >= self.gutter)
                    .collect();
            }
            if !gaps.is_empty() {
                end += 1;
            }
        }
        // A heading leaves the gap free by chance, and belongs to the text below that does not.
        while end < rows.len() && end > first + 1 && self.gaps(&rows[end - 1]).is_empty() {
            if distance(&rows[end - 1], &rows[end]) >= distance(&rows[end - 2], &rows[end - 1]) {
                break;
            }
            end -= 1;
        }
        end
    }
}

/// Distributes groups to what lies between the gaps.
fn split(groups: Vec<Group>, gaps: &[Gap]) -> Vec<Vec<Group>> {
    let mut parts = vec![Vec::new(); gaps.len() + 1];
    for group in groups {
        parts[gaps.partition_point(|gap| gap.1 <= group.start)].push(group);
    }
    parts
}

/// Splits groups wherever there is nothing from the start of the line to its end.
fn rows(mut groups: Vec<Group>) -> Vec<Vec<Group>> {
    groups.sort_by(|a, b| a.core().0.total_cmp(&b.core().0));
    let mut rows: Vec<Vec<Group>> = Vec::new();
    let mut end = f64::NEG_INFINITY;
    for group in groups {
        let (top, bottom) = group.core();
        match rows.last_mut() {
            Some(row) if top < end => row.push(group),
            _ => rows.push(vec![group]),
        }
        end = end.max(bottom);
    }
    rows
}

/// The empty space between two rows.
fn distance(row: &[Group], next: &[Group]) -> f64 {
    let bottom = row.iter().map(|group| group.bottom).fold(f64::NEG_INFINITY, f64::max);
    next.iter().map(|group| group.top).fold(f64::INFINITY, f64::min) - bottom
}

/// Whether two columns are read one after the other. Those of a table are not, and neither are the two sides of a
/// conversation, which take turns.
fn are_independent(left: &[Group], right: &[Group]) -> bool {
    let (few, many) = if left.len() <= right.len() { (left, right) } else { (right, left) };
    let is_beside = |group: &&Group| many.iter().any(|other| group.top < other.bottom && other.top < group.bottom);
    let beside: Vec<&Group> = few.iter().filter(is_beside).collect();
    if beside.is_empty() || 5 * beside.len() < 3 * few.len() {
        return false;
    }
    if (is_prose(left) && is_prose(right)) || (are_line_numbers(left) && is_program(right)) {
        return true;
    }
    let nearest = |group: &&Group| many.iter().map(|other| group.offset(other)).fold(f64::INFINITY, f64::min);
    let mut offsets: Vec<f64> = beside.iter().map(nearest).collect();
    offsets.sort_by(f64::total_cmp);
    offsets[offsets.len() / 2] > 0.25 || offsets[offsets.len() * 3 / 4] > 0.4
}

/// Whether most of the lines belong to paragraphs of three lines and more.
fn is_prose(groups: &[Group]) -> bool {
    let lines: Vec<usize> = groups.iter().map(|group| group.strips.len()).collect();
    2 * lines.iter().filter(|&&count| count > 2).sum::<usize>() >= lines.iter().sum::<usize>()
}

/// Whether these are numbers that count up, from top to bottom.
fn are_line_numbers(groups: &[Group]) -> bool {
    let numbers: Vec<u32> = groups.iter().filter_map(|group| group.first().text.parse().ok()).collect();
    numbers.len() > 2 && 5 * numbers.len() >= 4 * groups.len() && numbers.is_sorted_by(|number, next| number < next)
}

fn is_program(groups: &[Group]) -> bool {
    2 * groups.iter().filter(|group| letters::is_code(&group.first().text)).count() >= groups.len()
}
