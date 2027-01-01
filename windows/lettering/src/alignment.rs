//! Where the lines of a block begin, end or balance.

use crate::frame::Frame;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BlockAlignment {
    Leading,
    Center,
    Trailing,
}

/// A block among the others of its page, in points.
#[derive(Debug, Clone)]
pub(crate) struct Position {
    /// Around the letters of each line. There is at least one.
    pub lines: Vec<Frame>,
    /// What it stands on: a button, a card, a cell.
    pub container: Option<Frame>,
    /// Of the font.
    pub size: f64,
}

/// Further away than this many lines nothing belongs together.
const FARTHEST: f64 = 8.0;

/// Several lines tell by themselves. A single one is compared with what is above and below it, and with what it stands
/// on. That may also be the whole page. `others` are texts that stay as they are, and tell as much about where a column
/// begins.
pub(crate) fn alignments(blocks: &[Position], page: Option<Frame>, others: &[Frame]) -> Vec<BlockAlignment> {
    let areas: Vec<Frame> =
        blocks.iter().map(|block| Frame::around(block.lines.iter().copied()).unwrap_or_default()).collect();
    let everything = Frame::around(blocks.iter().filter_map(|block| block.container));
    let mut neighborhood = Neighborhood {
        blocks,
        areas,
        others,
        // Whatever stands in the middle of a page has its own middle there, or above that of all cards.
        middles: page.iter().chain(&everything).map(Frame::middle_x).collect(),
        told: Vec::new(),
    };
    let told = blocks.iter().enumerate().map(|(index, block)| {
        if block.lines.len() > 1 { Some(of_lines(&block.lines)) } else { neighborhood.evidence(index) }
    });
    neighborhood.told = told.collect();
    let known = |(index, told): (usize, &Option<BlockAlignment>)| told.unwrap_or_else(|| neighborhood.guess(index));
    neighborhood.told.iter().enumerate().map(known).collect()
}

fn of_lines(lines: &[Frame]) -> BlockAlignment {
    let spread = |edge: fn(&Frame) -> f64| {
        let ends = (f64::INFINITY, f64::NEG_INFINITY);
        let (low, high) = lines.iter().map(edge).fold(ends, |(low, high), place| (low.min(place), high.max(place)));
        high - low
    };
    let (left, center, right) = (spread(|line| line.left), spread(Frame::middle_x), spread(|line| line.right));
    let slack = lines.iter().map(|line| 0.02 * line.width()).fold(1.5, f64::max);
    if left <= slack || left <= center.min(right) {
        BlockAlignment::Leading
    } else if center <= right {
        BlockAlignment::Center
    } else {
        BlockAlignment::Trailing
    }
}

/// All there is to know about the blocks of a page.
struct Neighborhood<'a> {
    blocks: &'a [Position],
    /// Around all lines of each block.
    areas: Vec<Frame>,
    others: &'a [Frame],
    middles: Vec<f64>,
    /// What is certain. None for those that have to be guessed.
    told: Vec<Option<BlockAlignment>>,
}

impl Neighborhood<'_> {
    /// What the texts above and below a line say about it, or what it stands on. None when they say nothing.
    fn evidence(&self, index: usize) -> Option<BlockAlignment> {
        let (block, area) = (&self.blocks[index], self.areas[index]);
        let is_in_the_middle = is_in_the_middle(block, &area);
        let alike = self
            .blocks
            .iter()
            .zip(&self.areas)
            .enumerate()
            .filter(|(other, (neighbor, _))| *other != index && stand_alike(block.container, neighbor.container));
        let [left, center, right] = votes(&area, block.size, alike.map(|(_, (_, area))| *area));
        if left + center + right > 0 {
            // Texts of about the same length have both in common.
            let is_centered = center >= right && (center > left || (center == left && is_in_the_middle));
            return Some(if is_centered { BlockAlignment::Center } else { nearer(left, right) });
        }
        if is_in_the_middle {
            return Some(BlockAlignment::Center);
        }
        // The title of a column stands on something else than what is below it. A single one may only stand there by
        // chance, and so may the icon above a label.
        let below = self.areas.iter().chain(self.others).filter(|other| other.top >= area.bottom);
        let [left, center, right] = votes(&area, block.size, below.copied());
        (block.container.is_some() && left.max(right) > center.max(1)).then(|| nearer(left, right))
    }

    fn guess(&self, index: usize) -> BlockAlignment {
        let (block, area) = (&self.blocks[index], self.areas[index]);
        // The chosen one of several stands on something of its own.
        let row: Vec<usize> = (0..self.blocks.len())
            .filter(|&other| {
                let (place, container) = (self.areas[other], self.blocks[other].container);
                other != index
                    && place.top < area.bottom
                    && place.bottom > area.top
                    && (stand_alike(block.container, container) || are_nested(block.container, container))
            })
            .collect();
        let is_at_an_edge = self
            .areas
            .iter()
            .enumerate()
            .any(|(other, place)| other != index && (place.left - area.left).abs() <= slack(block.size));
        let is_near = |middle: &f64| (middle - area.middle_x()).abs() <= f64::max(2.0, 0.15 * block.size);
        if block.container.is_none() && row.is_empty() && !is_at_an_edge && self.middles.iter().any(is_near) {
            return BlockAlignment::Center;
        }
        // Several in a row, such as the names of tabs, stay where people have clicked on them, unless they are the
        // titles of columns.
        let alike: Vec<usize> =
            row.iter().copied().filter(|&other| stand_alike(block.container, self.blocks[other].container)).collect();
        let is_side =
            |told: &Option<BlockAlignment>| matches!(told, Some(BlockAlignment::Leading | BlockAlignment::Trailing));
        let is_head = alike.iter().any(|&other| is_side(&self.told[other]));
        let texts: Vec<Frame> = [index].iter().chain(&alike).map(|&other| self.areas[other]).collect();
        if !is_head && (row.len() > 1 || stand_in_segments(block, &texts)) {
            return BlockAlignment::Center;
        }
        let Some(container) = block.container else { return BlockAlignment::Leading };
        let (before, after) = (area.left - container.left, container.right - area.right);
        if after >= 0.0 && after < 0.25 * before { BlockAlignment::Trailing } else { BlockAlignment::Leading }
    }
}

/// The side that more texts have in common.
fn nearer(left: usize, right: usize) -> BlockAlignment {
    if left >= right { BlockAlignment::Leading } else { BlockAlignment::Trailing }
}

/// No measurement is more exact than this.
fn slack(size: f64) -> f64 {
    f64::max(1.5, 0.12 * size)
}

/// How many of the texts above and below a line have its left edge, its middle and its right edge.
fn votes(area: &Frame, size: f64, neighbors: impl Iterator<Item = Frame>) -> [usize; 3] {
    let (mut votes, slack) = ([0; 3], slack(size));
    let is_near = |neighbor: &Frame| {
        let distance = (neighbor.top - area.bottom).max(area.top - neighbor.bottom);
        (0.0..=FARTHEST * size).contains(&distance)
    };
    for neighbor in neighbors.filter(is_near) {
        let edges: [fn(&Frame) -> f64; 3] = [|frame| frame.left, Frame::middle_x, |frame| frame.right];
        for (vote, edge) in votes.iter_mut().zip(edges) {
            *vote += usize::from((edge(&neighbor) - edge(area)).abs() <= slack);
        }
    }
    votes
}

/// Whether each of several texts in a bar stands in the middle of an equal part of it. Some parts may have an icon.
fn stand_in_segments(block: &Position, texts: &[Frame]) -> bool {
    let Some(bar) = block.container else { return false };
    if texts.len() < 2 || bar.height() > 3.2 * block.size {
        return false;
    }
    (2..=5).any(|count| {
        let width = bar.width() / f64::from(count);
        texts.iter().all(|text| {
            let place = (text.middle_x() - bar.left) / width - 0.5;
            (place - place.round()).abs() * width <= 3.0
        })
    })
}

/// As on a button.
fn is_in_the_middle(block: &Position, area: &Frame) -> bool {
    block.container.is_some_and(|container| {
        let (before, after) = (area.left - container.left, container.right - area.right);
        before.min(after) > 0.0 && (before - after).abs() <= (0.03 * container.width()).clamp(2.0, 5.0)
    })
}

fn are_nested(one: Option<Frame>, other: Option<Frame>) -> bool {
    let Some((one, other)) = one.zip(other) else { return false };
    one.grown(1.0, 1.0).contains(other) || other.grown(1.0, 1.0).contains(one)
}

/// Whether two blocks stand on the same thing, or on two that are as wide and above each other, such as the rows of a
/// list.
fn stand_alike(one: Option<Frame>, other: Option<Frame>) -> bool {
    match (one, other) {
        (Some(one), Some(other)) => (one.left - other.left).abs() <= 2.0 && (one.right - other.right).abs() <= 2.0,
        (None, None) => true,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::BlockAlignment::{Center, Leading, Trailing};
    use super::*;

    fn line(left: f64, top: f64, width: f64) -> Frame {
        Frame::new(left, top, width, 14.0)
    }

    fn position(line: Frame, container: Option<Frame>, size: f64) -> Position {
        Position { lines: vec![line], container, size }
    }

    /// Of a line that has others around it.
    fn alignment(line: Frame, container: Option<Frame>, others: &[Position]) -> BlockAlignment {
        let blocks: Vec<Position> = [position(line, container, 13.0)].into_iter().chain(others.to_vec()).collect();
        alignments(&blocks, None, &[])[0]
    }

    #[test]
    fn several_lines_tell_by_themselves() {
        let lines = |places: [(f64, f64); 3]| {
            let place = |(index, (left, width)): (usize, (f64, f64))| line(left, index as f64 * 20.0, width);
            of_lines(&places.into_iter().enumerate().map(place).collect::<Vec<_>>())
        };
        assert_eq!(lines([(10.0, 300.0), (10.0, 280.0), (10.5, 90.0)]), Leading);
        assert_eq!(lines([(38.0, 272.0), (10.0, 298.0), (10.0, 90.0)]), Leading, "with an indentation");
        assert_eq!(lines([(10.0, 300.0), (60.0, 200.0), (110.0, 100.0)]), Center);
        assert_eq!(lines([(10.0, 300.0), (110.0, 200.0), (210.0, 100.0)]), Trailing);
    }

    #[test]
    fn a_single_line_goes_by_what_it_stands_on() {
        let button = Some(Frame::new(0.0, 0.0, 120.0, 30.0));
        assert_eq!(alignment(line(30.0, 8.0, 60.0), button, &[]), Center);
        assert_eq!(alignment(line(10.0, 8.0, 60.0), button, &[]), Leading);
        assert_eq!(alignment(line(52.0, 8.0, 60.0), button, &[]), Trailing);
        assert_eq!(alignment(line(300.0, 8.0, 60.0), None, &[]), Leading);
    }

    #[test]
    fn a_single_line_goes_by_its_neighbors() {
        let card = Some(Frame::new(0.0, 0.0, 300.0, 200.0));
        let near = |left: f64, top: f64, width: f64| position(line(left, top, width), card, 13.0);
        // It fills the card nearly from one side to the other, but begins where the title begins.
        assert_eq!(alignment(line(20.0, 40.0, 256.0), card, &[near(20.0, 16.0, 90.0)]), Leading);
        let others = [near(60.0, 16.0, 180.0), near(120.0, 64.0, 60.0)];
        assert_eq!(alignment(line(100.0, 40.0, 100.0), card, &others), Center);
        // The labels of a form end where their fields begin.
        let others = [near(20.0, 16.0, 80.0), near(45.0, 64.0, 55.0)];
        assert_eq!(alignment(line(60.0, 40.0, 40.0), card, &others), Trailing);
    }

    /// The title above three cards, and one that only begins where everything begins.
    #[test]
    fn a_title_stands_in_the_middle_of_its_page() {
        let page = Some(Frame::new(0.0, 0.0, 1100.0, 560.0));
        let card =
            |left: f64| position(line(left + 110.0, 240.0, 80.0), Some(Frame::new(left, 140.0, 300.0, 320.0)), 13.0);
        let title = |area: Frame, others: &[Position], page: Option<Frame>| {
            let blocks: Vec<Position> = [position(area, None, 28.0)].into_iter().chain(others.to_vec()).collect();
            alignments(&blocks, page, &[])[0]
        };
        let cards = [card(80.0), card(400.0), card(720.0)];
        assert_eq!(title(line(430.0, 60.0, 240.0), &cards, page), Center);
        // Only a part of the page was selected, but there are still the cards.
        assert_eq!(title(line(430.0, 60.0, 240.0), &cards, page.map(|page| page.moved(60.0, 0.0))), Center);
        assert_eq!(title(line(80.0, 60.0, 240.0), &cards, page), Leading);
        let paragraph = [position(line(300.0, 120.0, 200.0), None, 13.0)];
        let title = title(line(300.0, 60.0, 500.0), &paragraph, page);
        assert_eq!(title, Leading, "it begins where the text below it does");
    }

    #[test]
    fn the_chosen_one_of_several_belongs_to_them() {
        let (bar, chosen) = (Some(Frame::new(0.0, 0.0, 300.0, 28.0)), Some(Frame::new(2.0, 2.0, 96.0, 24.0)));
        let segments = [(30.0, chosen), (130.0, bar), (225.0, bar)];
        let segments = segments.map(|(left, container)| position(line(left, 7.0, 40.0), container, 13.0));
        assert_eq!(alignments(&segments, None, &[]), [Center; 3]);
        // Nobody has read the first one, but the others stand in the middle of a third each.
        let others = [(129.0, 42.0), (222.0, 56.0)];
        let others = others.map(|(left, width)| position(line(left, 7.0, width), bar, 13.0));
        assert_eq!(alignments(&others, None, &[]), [Center; 2]);
        // A bar that only has something at both of its ends.
        let status = [(20.0, 90.0), (236.0, 44.0)];
        let status = status.map(|(left, width)| position(line(left, 7.0, width), bar, 11.0));
        assert_eq!(alignments(&status, None, &[]), [Leading, Trailing]);
    }

    /// The head of a table, and what is below it. The dates are no texts to translate, but they show where the column
    /// begins.
    #[test]
    fn the_title_of_a_column_stands_where_the_column_does() {
        let (head, row) = (Frame::new(0.0, 0.0, 860.0, 40.0), Frame::new(16.0, 41.0, 828.0, 48.0));
        let title = |left: f64, width: f64| position(line(left, 14.0, width), Some(head), 12.0);
        let blocks = [
            title(28.0, 30.0),
            title(342.0, 40.0),
            title(512.0, 60.0),
            title(806.0, 26.0),
            position(line(28.0, 58.0, 120.0), Some(row), 13.0),
            position(line(28.0, 108.0, 90.0), Some(row.moved(0.0, 50.0)), 13.0),
            position(line(376.0, 58.0, 36.0), Some(Frame::new(342.0, 54.0, 104.0, 23.0)), 11.0),
        ];
        let (dates, sizes) =
            ([line(512.0, 58.0, 80.0), line(512.0, 108.0, 78.0)], [line(780.0, 58.0, 52.0), line(790.0, 108.0, 42.0)]);
        let found = alignments(&blocks, None, &[dates, sizes].concat());
        assert_eq!(found, [Leading, Leading, Leading, Trailing, Leading, Leading, Center]);
    }

    #[test]
    fn tabs_stay_where_they_are() {
        let tabs = [40.0, 120.0, 210.0].map(|left| position(line(left, 10.0, 50.0), None, 13.0));
        assert_eq!(alignments(&tabs, None, &[]), [Center; 3]);
        assert_eq!(alignments(&tabs[..2], None, &[]), [Leading; 2]);
    }
}
