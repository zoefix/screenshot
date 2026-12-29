//! Which lines belong together, and in which order people read them. Goes by nothing but their text and their places.

mod flow;
mod group;
mod join;
mod marker;
mod order;
mod strip;
#[cfg(test)]
mod tests;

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

/// Lines that belong together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ArrangedBlock {
    pub kind: BlockKind,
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
