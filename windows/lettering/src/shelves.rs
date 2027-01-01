//! Puts boxes next to each other in rows, the highest ones first, so that they take up little room together.

use crate::frame::Part;

/// Between two boxes, so that nothing of a neighbor is seen when one of them is shown smaller.
const GAP: i32 = 2;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Shelves {
    /// In the order of the boxes, and just as large.
    pub places: Vec<Part>,
    /// Of all of them together.
    pub width: i32,
    pub height: i32,
}

impl Shelves {
    /// `boxes` are widths and heights.
    pub fn new(boxes: &[(i32, i32)]) -> Self {
        let content: f64 = boxes.iter().map(|(width, height)| f64::from(width + GAP) * f64::from(height + GAP)).sum();
        let widest = boxes.iter().map(|(width, _)| *width).max().unwrap_or_default();
        // About as wide as it gets high.
        let limit = ((1.1 * content.sqrt()) as i32).max(widest);
        let mut order: Vec<usize> =
            (0..boxes.len()).filter(|&index| boxes[index].0 > 0 && boxes[index].1 > 0).collect();
        order.sort_by_key(|&index| std::cmp::Reverse(boxes[index].1));

        let mut shelves = Self { places: vec![Part::default(); boxes.len()], width: 0, height: 0 };
        let (mut left, mut top, mut row) = (0, 0, 0);
        for index in order {
            let (width, height) = boxes[index];
            if left > 0 && left + width > limit {
                (left, top, row) = (0, top + row + GAP, 0);
            }
            shelves.places[index] = Part::new(left, top, width, height);
            row = row.max(height);
            (shelves.width, shelves.height) = (shelves.width.max(left + width), shelves.height.max(top + row));
            left += width + GAP;
        }
        shelves
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boxes_take_up_little_room() {
        let boxes = [(100, 20), (40, 60), (0, 0), (300, 30), (80, 60)];
        let shelves = Shelves::new(&boxes);
        for (index, (place, size)) in shelves.places.iter().zip(boxes).enumerate() {
            assert_eq!((place.width(), place.height()), size);
            assert!(place.right <= shelves.width && place.bottom <= shelves.height, "{place:?}");
            for other in shelves.places[index + 1..].iter().filter(|other| !other.is_empty()) {
                assert!(place.is_empty() || place.grown(1).shared_with(*other).is_empty(), "{place:?}, {other:?}");
            }
        }
        assert!(shelves.width == 300 && shelves.height < 160, "{shelves:?}");
    }

    #[test]
    fn nothing_takes_up_no_room() {
        assert_eq!(Shelves::new(&[]), Shelves { places: Vec::new(), width: 0, height: 0 });
        assert_eq!(Shelves::new(&[(0, 0)]).height, 0);
    }
}
