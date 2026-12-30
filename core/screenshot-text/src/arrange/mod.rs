//! Which lines belong together, and in which order people read them. Goes by nothing but their text and their places.

mod flow;
mod group;
mod join;
mod layout;
mod marker;
mod order;
mod strip;
mod table;
#[cfg(test)]
mod tests;

/// How far from the edge a line still begins at it, in letters. Nobody measures more exactly.
const EDGE: f64 = 0.75;

/// A line of text and the box around it, in pixels or any other unit from the top left corner.
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedLine {
    pub text: String,
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

/// What a block of text seems to be.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlockKind {
    Paragraph,
    Heading,
    ListItem,
    TableCell,
    /// A short text on its own, as on a button, on a tab or in a menu.
    Button,
}

/// Where a cell is, each number counted from 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CellPlace {
    pub table: u32,
    pub row: u32,
    pub column: u32,
}

/// Lines that belong together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArrangedBlock {
    pub kind: BlockKind,
    /// Only for a cell of a table. Several blocks may be in the same one.
    pub cell: Option<CellPlace>,
    /// Which of the given lines these are, in the order people read them.
    pub lines: Vec<u32>,
    /// The way a person would type it: without the breaks that only the width of the page has caused.
    pub text: String,
}

/// Puts lines together to blocks, in the order people read them. Lines without text or without a place are left out.
pub fn arrange(lines: &[PlacedLine]) -> Vec<ArrangedBlock> {
    let strips = strip::strips(lines);
    let Some(body) = strip::body_size(&strips) else { return Vec::new() };
    let has_gaps = join::has_gaps(&strips);
    let groups = order::ordered(flow::groups(strips), body);
    group::listed(groups).into_iter().map(|group| group.into_block(body, has_gaps)).collect()
}

/// All blocks as one text. The cells of a table are separated by tabs, the way spreadsheets take them.
pub fn transcript(blocks: &[ArrangedBlock]) -> String {
    let mut text = String::new();
    let mut last: Option<CellPlace> = None;
    for (index, block) in blocks.iter().enumerate() {
        let Some(cell) = block.cell else {
            if index > 0 {
                text.push('\n');
            }
            text.push_str(&block.text);
            last = None;
            continue;
        };
        match last.filter(|last| (last.table, last.row) == (cell.table, cell.row)) {
            Some(last) if last.column == cell.column => text.push(' '),
            Some(last) => text.extend((last.column..cell.column).map(|_| '\t')),
            None => {
                if index > 0 {
                    text.push('\n');
                }
                text.extend((0..cell.column).map(|_| '\t'));
            }
        }
        text.push_str(&block.text.replace(['\n', '\t'], " "));
        last = Some(cell);
    }
    text
}

/// The lines the way they are on the screen: every line and every indentation is kept, and what is side by side stays
/// side by side. For programs, tables made of letters, poems and everything else that lives from its form.
pub fn layout(lines: &[PlacedLine]) -> String {
    layout::text(strip::strips(lines))
}
