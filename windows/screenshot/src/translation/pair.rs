//! Where the original and its translation go when both are in sight: next to each other or one above the other, whichever
//! shows them larger, and as close as possible to where the translation is already. In pixels of the desktop.

use super::places::{BAR_ROOM, Ground};
use crate::geometry::{Area, Point, Size};

/// For the title above a picture, in points.
pub const TITLE: f64 = 30.0;
/// Between both pictures, next to each other or one above the other.
const GAP: f64 = 32.0;
const ROW_GAP: f64 = 18.0;
const MARGIN: f64 = 24.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pair {
    pub original: Area,
    pub translation: Area,
}

impl Pair {
    /// `size` is that of the picture, which never gets larger than that. `place` is where it is now.
    pub fn new(size: Size, place: Area, ground: &Ground) -> Self {
        let [title, gap, row_gap, margin, bar] =
            [TITLE, GAP, ROW_GAP, MARGIN, BAR_ROOM].map(|points| ground.pixels(points));
        let free = ground.free;
        let room = Area {
            left: free.left + margin,
            top: free.top + margin / 2,
            right: free.right - margin,
            bottom: free.bottom - bar,
        };
        let share = |room: i32, length: i32| f64::from(room.max(1)) / f64::from(length.max(1));
        let (width, height) = (size.width, size.height);
        let beside = share((room.width() - gap) / 2, width).min(share(room.height() - title, height)).min(1.0);
        let down = (room.height() - row_gap - 2 * title) / 2;
        let below = share(room.width(), width).min(share(down, height)).min(1.0);
        let (is_stacked, factor) = (below > beside, beside.max(below).max(0.02));
        // Rounded down, or both together would need a pixel more than there is.
        let side = |length: i32| ((f64::from(length) * factor + 1e-6).floor() as i32).max(1);
        let card = Size { width: side(width), height: side(height) };
        let whole = if is_stacked {
            Size { width: card.width, height: 2 * (card.height + title) + row_gap }
        } else {
            Size { width: 2 * card.width + gap, height: card.height + title }
        };

        // The translation would like to stay in its place, with the original left of it or above it.
        let (x, y) = (place.middle().x - card.width / 2, place.middle().y - card.height / 2);
        let wanted = Point::new(if is_stacked { x } else { x - card.width - gap }, y + card.height - whole.height);
        let corner = Area::new(wanted, whole).kept_within(room).origin();
        let original = Area::new(corner.moved(0, title), card);
        let translation = if is_stacked {
            original.moved(0, card.height + row_gap + title)
        } else {
            original.moved(card.width + gap, 0)
        };
        Self { original, translation }
    }

    /// The user has moved both.
    pub fn moved(self, dx: i32, dy: i32) -> Self {
        Self { original: self.original.moved(dx, dy), translation: self.translation.moved(dx, dy) }
    }

    /// Both pictures with their titles, which are so high.
    pub fn frame(self, title: i32) -> Area {
        let Self { original, translation } = self;
        Area { left: original.left, top: original.top - title, right: translation.right, bottom: translation.bottom }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const GROUND: Ground = Ground {
        all: Area { left: 0, top: 0, right: 1440, bottom: 900 },
        free: Area { left: 0, top: 32, right: 1440, bottom: 830 },
        scale: 1.0,
    };

    fn pair(place: Area) -> Pair {
        Pair::new(place.size(), place, &GROUND)
    }

    #[test]
    fn the_translation_stays_where_it_is() {
        let place = Area { left: 520, top: 120, right: 920, bottom: 680 };
        let pair = pair(place);
        assert_eq!((pair.translation, pair.original), (place, place.moved(-432, 0)));
        assert_eq!(pair.frame(30), Area { left: 88, top: 90, right: 920, bottom: 680 });
        let moved = pair.moved(10, -5);
        assert_eq!((moved.translation, moved.frame(30)), (place.moved(10, -5), pair.frame(30).moved(10, -5)));
    }

    #[test]
    fn whatever_shows_them_larger() {
        let stacked = pair(Area { left: 120, top: 300, right: 1320, bottom: 550 });
        assert!(stacked.original.width() == 1200 && stacked.original.bottom < stacked.translation.top);
        assert_eq!(stacked.original.left, stacked.translation.left);
        let beside = pair(Area { left: 120, top: 100, right: 820, bottom: 700 });
        assert!(beside.original.right < beside.translation.left && beside.original.top == beside.translation.top);
        assert!(beside.original.width() < 700);
    }

    #[test]
    fn nothing_leaves_the_screen_or_grows() {
        for (width, height) in [60, 500, 1440, 5000].into_iter().flat_map(|x| [40, 300, 900, 4000].map(|y| (x, y))) {
            for corner in [Point::new(0, 0), Point::new(1300, 800), Point::new(-400, 300)] {
                let size = Size { width, height };
                let pair = Pair::new(size, Area::new(corner, size), &GROUND);
                let frame = pair.frame(30);
                assert_eq!(GROUND.free.shared_with(frame), Some(frame), "{size:?} at {corner:?}");
                assert_eq!(pair.original.shared_with(pair.translation), None, "{size:?}");
                assert_eq!(pair.original.size(), pair.translation.size(), "{size:?}");
                let card = pair.original.size();
                assert!(card.width <= width && card.height <= height, "{size:?}");
                // The same shape, as far as whole pixels allow that.
                let wanted = f64::from(card.width) * f64::from(height) / f64::from(width);
                let most = 1.0 + f64::from(height) / f64::from(width);
                assert!((f64::from(card.height) - wanted).abs() <= most, "{size:?} becomes {card:?}");
            }
        }
    }

    #[test]
    fn lengths_follow_the_monitor() {
        let fine = Ground { scale: 2.0, free: Area { left: 0, top: 0, right: 3840, bottom: 2080 }, ..GROUND };
        let place = Area { left: 2000, top: 400, right: 2800, bottom: 1400 };
        let pair = Pair::new(place.size(), place, &fine);
        assert_eq!((pair.translation, pair.original), (place, place.moved(-864, 0)));
    }
}
