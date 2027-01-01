//! Finds the lines of programs. "return" is a word of English as well, so the lines around it have to tell.

use std::mem;

use screenshot_reading::Area;
use screenshot_translate::code_lengths;

/// Compared with the height of a line: how far the next one may be, with an empty one between them, and how far it may
/// be indented.
const FARTHEST: f32 = 3.4;
const WIDEST: f32 = 14.0;
/// More lines than on any screen, and so few that comparing them takes no time.
const MOST: usize = 2_000;

pub struct ProgramLine<'a> {
    pub text: &'a str,
    pub area: Area,
}

/// How much of the beginning of each line is code, in bytes.
pub fn code(lines: &[ProgramLine<'_>]) -> Vec<usize> {
    let mut result = vec![0; lines.len()];
    for group in groups(&lines[..lines.len().min(MOST)]).iter().filter(|group| group.len() > 1) {
        let texts: Vec<&str> = group.iter().map(|&index| lines[index].text).collect();
        for (&index, length) in group.iter().zip(code_lengths(&texts)) {
            result[index] = length;
        }
    }
    result
}

/// Lines that are near each other and about as high, from top to bottom.
fn groups(lines: &[ProgramLine<'_>]) -> Vec<Vec<usize>> {
    let middle = |index: usize| lines[index].area.y + lines[index].area.height / 2.0;
    let by_middle = |one: &usize, other: &usize| middle(*one).total_cmp(&middle(*other));
    let mut order: Vec<usize> = (0..lines.len()).collect();
    order.sort_by(by_middle);

    let mut groups: Vec<Vec<usize>> = Vec::new();
    let mut own = vec![0; lines.len()];
    for (place, &index) in order.iter().enumerate() {
        let area = lines[index].area;
        let is_near =
            |other: &&usize| middle(index) - middle(**other) <= FARTHEST * area.height.max(lines[**other].area.height);
        let near = order[..place].iter().rev().take_while(is_near).filter(|other| is_alike(lines[**other].area, area));
        let near: Vec<usize> = near.map(|other| own[*other]).collect();
        let Some(&first) = near.first() else {
            own[index] = groups.len();
            groups.push(vec![index]);
            continue;
        };
        own[index] = first;
        groups[first].push(index);
        // It may be what two groups have in common.
        for other in near.into_iter().filter(|other| *other != first) {
            let members = mem::take(&mut groups[other]);
            members.iter().for_each(|&member| own[member] = first);
            groups[first].extend(members);
            groups[first].sort_by(by_middle);
        }
    }
    groups
}

fn is_alike(before: Area, area: Area) -> bool {
    before.height.max(area.height) <= 1.7 * before.height.min(area.height)
        && (before.x - area.x).abs() <= WIDEST * area.height
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(text: &str, x: f32, y: f32) -> ProgramLine<'_> {
        ProgramLine { text, area: Area { x, y, width: text.len() as f32 * 15.0, height: 30.0 } }
    }

    #[test]
    fn what_lies_between_two_groups_makes_them_one() {
        // The first two are too far apart from each other, until the third one comes.
        let lines = [line("a", 0.0, 0.0), line("b", 700.0, 10.0), line("c", 350.0, 50.0), line("d", 0.0, 900.0)];
        assert_eq!(groups(&lines), [vec![], vec![0, 1, 2], vec![3]]);
    }

    #[test]
    fn a_single_line_tells_nothing() {
        assert_eq!(code(&[line("return", 0.0, 0.0), line("return", 0.0, 900.0)]), [0, 0]);
        assert!(code(&[]).is_empty());
    }
}
