//! All translations as one text, the way somebody would type them.

use screenshot_reading::{Area, BlockKind};
use screenshot_translation::PageBlock;

/// Compared with the height of a line: with more air than that between two blocks, something new begins.
const AIR: f32 = 0.8;

/// `blocks` are in the order people read them, each with the words that are shown for it.
pub fn joined<'a>(blocks: impl Iterator<Item = (&'a PageBlock, &'a str)>) -> String {
    let (mut text, mut last) = (String::new(), None);
    for (block, words) in blocks {
        let words = words.trim();
        if words.is_empty() {
            continue;
        }
        if let Some(last) = last {
            text.push_str(between(last, block));
        }
        text.push_str(words);
        last = Some(block);
    }
    text
}

fn between(last: &PageBlock, next: &PageBlock) -> &'static str {
    let (before, after) = (last.area, next.area);
    if last.kind == BlockKind::TableCell && next.kind == BlockKind::TableCell && is_same_row(before, after) {
        return "\t";
    }
    // Whatever begins further up is in another column.
    let is_elsewhere = after.bottom() <= before.y;
    let is_far = after.y - before.bottom() > AIR * line_height(last).min(line_height(next));
    if is_elsewhere || is_far { "\n\n" } else { "\n" }
}

fn is_same_row(one: Area, other: Area) -> bool {
    let shared = one.bottom().min(other.bottom()) - one.y.max(other.y);
    2.0 * shared > one.height.min(other.height)
}

fn line_height(block: &PageBlock) -> f32 {
    block.lines.iter().map(|line| line.width.min(line.height)).reduce(f32::max).unwrap_or(block.area.height)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(id: u32, x: f32, y: f32, width: f32, kind: BlockKind) -> PageBlock {
        let area = Area { x, y, width, height: 20.0 };
        PageBlock {
            id,
            kind,
            text: id.to_string(),
            area,
            lines: vec![area],
            language: Some("en".into()),
            is_kept: false,
            mark: None,
        }
    }

    fn joined(blocks: &[PageBlock]) -> String {
        super::joined(blocks.iter().map(|block| (block, block.text.as_str())))
    }

    #[test]
    fn an_empty_line_stands_where_the_original_had_air() {
        let blocks = [(1, 0.0), (2, 26.0), (3, 80.0)].map(|(id, y)| block(id, 0.0, y, 200.0, BlockKind::Paragraph));
        assert_eq!(joined(&blocks), "1\n2\n\n3");
        assert_eq!(joined(&[]), "");
    }

    #[test]
    fn another_column_is_another_text() {
        let blocks = [(1, 0.0, 200.0), (2, 150.0, 0.0)].map(|(id, x, y)| block(id, x, y, 100.0, BlockKind::Heading));
        assert_eq!(joined(&blocks), "1\n\n2");
    }

    #[test]
    fn tables_are_made_for_spreadsheets() {
        let cells: Vec<PageBlock> = (0..6_u8)
            .map(|index| {
                let (x, y) = (f32::from(index % 3) * 100.0, f32::from(index / 3) * 26.0);
                block(index.into(), x, y, 60.0, BlockKind::TableCell)
            })
            .collect();
        assert_eq!(joined(&cells), "0\t1\t2\n3\t4\t5");
    }

    #[test]
    fn nothing_is_left_out_without_a_reason() {
        let mut blocks = [(1, 0.0), (2, 26.0)].map(|(id, y)| block(id, 0.0, y, 200.0, BlockKind::Paragraph));
        blocks[0].text = " \n".into();
        assert_eq!(joined(&blocks), "2");
    }
}
