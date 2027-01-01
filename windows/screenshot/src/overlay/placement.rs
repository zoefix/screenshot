//! Where the things around a selection go. The same rules as on macOS (`Placement.swift`), in pixels.

use crate::geometry::{Area, Point, Size};

/// Lengths in points become whole pixels.
pub fn pixels(points: f32, scale: f32) -> i32 {
    (points * scale).round() as i32
}

/// Below the area, above it when there is no room, and inside it as a last resort. Never outside of `visible`. `badge` is
/// what may lie above the area already. On the far side there is room for the options of a tool.
pub fn bar(size: Size, around: Area, badge: Option<Area>, visible: Area, scale: f32) -> Point {
    let gap = pixels(16.0, scale);
    let limits = visible.grown(-pixels(12.0, scale));
    let middle = around.left + around.width() / 2;
    let x = (middle - size.width / 2).min(limits.right - size.width).max(limits.left);
    let below = around.bottom + gap;
    let mut above = around.top - gap - size.height;
    let near = pixels(8.0, scale);
    if let Some(badge) = badge
        && badge.bottom <= around.top
        && Area::new(Point::new(x, above), size).grown(near).shared_with(badge).is_some()
    {
        above = badge.top - near - size.height;
    }
    let extra = pixels(super::palette::ROOM, scale);
    let y = if below + size.height + extra <= limits.bottom {
        below
    } else if above - extra >= limits.top {
        above
    } else {
        around.bottom.min(limits.bottom) - size.height - if around.bottom > limits.bottom { 0 } else { gap }
    };
    Point::new(x, y)
}

/// Above the right end of the area, or just inside of it when the area touches the top.
pub fn badge(size: Size, around: Area, visible: Area, scale: f32) -> Point {
    let gap = pixels(10.0, scale);
    let limits = visible.grown(-pixels(6.0, scale));
    let x = (around.right - size.width).min(limits.right - size.width).max(limits.left);
    let above = around.top - gap - size.height;
    Point::new(x, if above >= limits.top { above } else { around.top.max(limits.top) + gap })
}

/// Next to the pointer, on the side with room.
pub fn loupe(size: Size, at: Point, visible: Area, scale: f32) -> Point {
    let distance = pixels(22.0, scale);
    let limits = visible.grown(-pixels(12.0, scale));
    let along = |at: i32, length: i32, low: i32, high: i32| {
        let place = if at + distance + length <= high { at + distance } else { at - distance - length };
        place.min(high - length).max(low)
    };
    Point::new(along(at.x, size.width, limits.left, limits.right), along(at.y, size.height, limits.top, limits.bottom))
}

#[cfg(test)]
mod tests {
    use super::*;

    const VISIBLE: Area = Area { left: 0, top: 0, right: 1920, bottom: 1040 };
    const BAR: Size = Size { width: 200, height: 36 };

    fn area(left: i32, top: i32, right: i32, bottom: i32) -> Area {
        Area { left, top, right, bottom }
    }

    #[test]
    fn the_bar_goes_where_there_is_room() {
        assert_eq!(bar(BAR, area(500, 200, 900, 600), None, VISIBLE, 1.0), Point::new(600, 616));
        // It would fit, but the options below it would not.
        assert_eq!(bar(BAR, area(500, 700, 900, 960), None, VISIBLE, 1.0), Point::new(600, 648));
        // No room below, so above, and further up when the size is there already.
        let low = area(500, 700, 900, 1030);
        assert_eq!(bar(BAR, low, None, VISIBLE, 1.0), Point::new(600, 648));
        let badge = area(700, 664, 900, 690);
        assert_eq!(bar(BAR, low, Some(badge), VISIBLE, 1.0), Point::new(600, 620));
        // The area fills the monitor, so inside of it.
        assert_eq!(bar(BAR, VISIBLE, None, VISIBLE, 1.0), Point::new(860, 992));
        // Never beyond the sides.
        assert_eq!(bar(BAR, area(0, 100, 40, 140), None, VISIBLE, 1.0).x, 12);
        assert_eq!(bar(BAR, area(1900, 100, 1920, 140), None, VISIBLE, 1.0).x, 1708);
    }

    #[test]
    fn the_size_stands_above_the_right_end() {
        let size = Size { width: 100, height: 26 };
        assert_eq!(badge(size, area(500, 200, 900, 600), VISIBLE, 1.0), Point::new(800, 164));
        assert_eq!(badge(size, area(500, 0, 900, 600), VISIBLE, 1.0), Point::new(800, 16));
        assert_eq!(badge(size, area(0, 200, 30, 600), VISIBLE, 1.0).x, 6);
    }

    #[test]
    fn the_loupe_stays_next_to_the_pointer() {
        let size = Size { width: 120, height: 160 };
        assert_eq!(loupe(size, Point::new(100, 100), VISIBLE, 1.0), Point::new(122, 122));
        assert_eq!(loupe(size, Point::new(1900, 1030), VISIBLE, 1.0), Point::new(1758, 848));
        assert_eq!(loupe(size, Point::new(100, 100), VISIBLE, 2.0), Point::new(144, 144));
    }
}
