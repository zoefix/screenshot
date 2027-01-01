//! Where the panel for a long image goes, and where the things on it are. Lengths are points, unless they say
//! otherwise.

use crate::geometry::{Area, Point, Size};

pub const WIDTH: f32 = 212.0;
pub const RADIUS: f32 = 22.0;
/// All of the image in small is no larger than this.
pub const PREVIEW: (f32, f32) = (176.0, 320.0);
/// The side of a round button, and the height of a large one.
pub const CONTROL: f32 = 28.0;
pub const BUTTON: f32 = 36.0;

const ACROSS: f32 = 16.0;
const DOWN: f32 = 14.0;
const GAP: f32 = 10.0;
const LENGTH: f32 = 16.0;
/// Between the panel and the area, and between the panel and the edges of the monitor.
const DISTANCE: f32 = 16.0;
const EDGE: f32 = 12.0;
/// The names of buttons are as high, above the panel and with a little space below them.
pub const NAME: f32 = 24.0;
pub const NAME_GAP: f32 = 6.0;
/// The panel gets higher by as much while the image grows.
const GROWTH: f32 = PREVIEW.1 + 2.0 * GAP + LENGTH;

/// Left, top, width and height.
pub type Place = [f32; 4];

/// How wide the words on it can be.
pub const ROOM: f32 = WIDTH - 2.0 * ACROSS;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layout {
    pub height: f32,
    pub play: Place,
    pub direction: Place,
    /// Where the words begin.
    pub words: (f32, f32),
    pub preview: Option<Place>,
    /// The middle of the line with the length.
    pub length: f32,
    pub done: Place,
    pub cancel: Place,
}

impl Layout {
    /// `words` is the height of what it says, and `preview` the size of the image in small, if there is one. The
    /// controls stay under the pointer, whatever comes below them.
    pub fn new(words: f32, preview: Option<(f32, f32)>) -> Self {
        let mut top = DOWN;
        let mut next = |height: f32, gap: f32| {
            let place = top;
            top += height + gap;
            place
        };
        let controls = next(CONTROL, GAP);
        let words = next(words, GAP);
        let preview = preview.map(|(width, height)| {
            let left = ((WIDTH - width) / 2.0).round();
            [left, next(height, GAP / 2.0), width, height]
        });
        let length = preview.map_or(0.0, |_| next(LENGTH, GAP)) + LENGTH / 2.0;
        let done = next(BUTTON, GAP * 0.8);
        let cancel = next(BUTTON, DOWN);
        Self {
            height: top,
            play: [ACROSS, controls, CONTROL, CONTROL],
            direction: [ACROSS + CONTROL + 6.0, controls, ROOM - CONTROL - 6.0, CONTROL],
            words: (ACROSS, words),
            preview,
            length,
            done: [ACROSS, done, ROOM, BUTTON],
            cancel: [ACROSS, cancel, ROOM, BUTTON],
        }
    }
}

/// How large the image is in small: as large as there is room for, but no line.
pub fn preview(width: u32, height: u32, scale: f32) -> (f32, f32) {
    let (width, height) = (width.max(1) as f32 / scale, height.max(1) as f32 / scale);
    let factor = (PREVIEW.0 / width).min(PREVIEW.1 / height).min(1.0);
    ((width * factor).round().max(12.0), (height * factor).round().max(12.0))
}

fn pixels(points: f32, scale: f32) -> i32 {
    (points * scale).round() as i32
}

/// Right of the area, left of it, or inside of its right edge, in pixels. There is room for the panel to grow.
pub fn beside(size: Size, area: Area, work: Area, scale: f32) -> Point {
    let (distance, limits) = (pixels(DISTANCE, scale), work.grown(-pixels(EDGE, scale)));
    let (right, left) = (area.right + distance, area.left - distance - size.width);
    let x = if right + size.width <= limits.right {
        right
    } else if left >= limits.left {
        left
    } else {
        limits.right - size.width
    };
    let lowest = limits.bottom - size.height - pixels(GROWTH, scale);
    Point::new(x, area.top.min(lowest).max(limits.top))
}

/// Whether the panel would be in pictures of the area, with its shadow and the names above it. Next to the area it is not.
pub fn is_in_the_way(panel: Area, area: Area, scale: f32) -> bool {
    let (across, above) = (pixels(DISTANCE, scale), pixels(NAME + NAME_GAP, scale));
    let Area { left, top, right, bottom } = panel.grown(across);
    Area { left, top: top - above, right, bottom }.shared_with(area).is_some()
}

/// The same place for a panel that has become higher or lower. It grows downwards as long as there is room.
pub fn resized(place: Area, size: Size, work: Area, scale: f32) -> Area {
    let limits = work.grown(-pixels(EDGE, scale));
    let top = place.top.min(limits.bottom - size.height).max(limits.top.min(place.top));
    Area::new(Point::new(place.left, top), size)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORK: Area = Area { left: 0, top: 0, right: 1920, bottom: 1040 };
    const SIZE: Size = Size { width: 212, height: 190 };

    fn area(left: i32, top: i32, right: i32, bottom: i32) -> Area {
        Area { left, top, right, bottom }
    }

    #[test]
    fn everything_has_a_place_of_its_own() {
        let bare = Layout::new(32.0, None);
        assert_eq!((bare.play[1], bare.direction[1], bare.words.1), (14.0, 14.0, 52.0));
        assert_eq!((bare.done[1], bare.cancel[1], bare.height), (94.0, 138.0, 188.0));
        assert_eq!(bare.direction[0] + bare.direction[2], WIDTH - ACROSS);
        let full = Layout::new(32.0, Some((40.0, 320.0)));
        assert_eq!(full.preview, Some([86.0, 94.0, 40.0, 320.0]));
        assert_eq!((full.length, full.done[1]), (427.0, 445.0));
        // Nothing above the picture moves when it comes.
        assert_eq!((full.play, full.direction, full.words), (bare.play, bare.direction, bare.words));
    }

    #[test]
    fn a_long_image_fits_and_stays_visible() {
        assert_eq!(preview(1200, 800, 1.0), (176.0, 117.0));
        assert_eq!(preview(1200, 9000, 1.0), (43.0, 320.0));
        assert_eq!(preview(1200, 60_000, 2.0), (12.0, 320.0), "otherwise it would be a line");
        assert_eq!(preview(100, 100, 2.0), (50.0, 50.0));
    }

    #[test]
    fn the_panel_is_in_the_way_only_where_it_would_be_seen() {
        let is_in_the_way = |area: Area| is_in_the_way(Area::new(beside(SIZE, area, WORK, 1.0), SIZE), area, 1.0);
        assert!(!is_in_the_way(area(300, 200, 1100, 900)) && !is_in_the_way(area(900, 200, 1800, 900)));
        // There is no room next to these.
        assert!(is_in_the_way(area(0, 0, 1920, 1040)) && is_in_the_way(area(200, 200, 1750, 900)));
        // Names of buttons appear above it.
        let (panel, above) = (area(300, 500, 512, 690), |bottom| area(300, 100, 900, bottom));
        assert!(super::is_in_the_way(panel, above(455), 1.0) && !super::is_in_the_way(panel, above(454), 1.0));
        assert!(!super::is_in_the_way(panel, area(300, 706, 900, 900), 1.0));
    }

    #[test]
    fn the_panel_goes_where_there_is_room() {
        assert_eq!(beside(SIZE, area(300, 200, 1100, 900), WORK, 1.0), Point::new(1116, 200));
        assert_eq!(beside(SIZE, area(900, 200, 1800, 900), WORK, 1.0), Point::new(672, 200));
        // The area is as wide as the monitor.
        assert_eq!(beside(SIZE, area(0, 0, 1920, 1040), WORK, 1.0), Point::new(1696, 12));
        // 356 points are for what comes later.
        assert_eq!(beside(SIZE, area(300, 700, 1100, 900), WORK, 1.0), Point::new(1116, 482));
    }

    #[test]
    fn it_grows_down_and_only_then_up() {
        let place = Area::new(Point::new(1116, 200), SIZE);
        let higher = Size { height: 500, ..SIZE };
        assert_eq!(resized(place, higher, WORK, 1.0), area(1116, 200, 1328, 700));
        let low = Area::new(Point::new(1116, 700), SIZE);
        assert_eq!(resized(low, higher, WORK, 1.0), area(1116, 528, 1328, 1028));
        // The user has moved it up to the edge.
        let moved = Area::new(Point::new(1116, 3), SIZE);
        assert_eq!(resized(moved, higher, WORK, 1.0).top, 3);
    }
}
