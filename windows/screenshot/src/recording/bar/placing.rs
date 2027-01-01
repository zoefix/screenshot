//! Where the bar goes, on which side of it there is room for more, and whether anybody may see it from elsewhere. All
//! of this is in pixels of the desktop.

use screenshot_settings::{CameraCorner, ThumbnailSide};

use crate::geometry::{Area, Point, Size};

/// Between the bar and the area. Above it the bar needs more, because its shadow falls downwards.
const BELOW: f32 = 16.0;
const ABOVE: f32 = 20.0;
/// Between the bar and the edges of the screen, and how far up it stands when it has the screen for itself.
const EDGE: f32 = 12.0;
const CORNER: f32 = 20.0;
const LOW: f32 = 40.0;
/// Between the bar and the tools for drawing.
const GAP: f32 = 8.0;
/// How far its shadow can be seen: to the sides, upwards and downwards.
const SHADOW: [f32; 3] = [14.0, 10.0, 18.0];

/// The side of the bar that is away from the recorded area. Names of buttons, menus and the tools for drawing go there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Above,
    Below,
}

fn pixels(points: f32, scale: f32) -> i32 {
    (points * scale).round() as i32
}

/// Everything that can be seen of a bar.
fn seen(bar: Area, scale: f32) -> Area {
    let [across, up, down] = SHADOW.map(|points| pixels(points, scale));
    Area { left: bar.left - across, top: bar.top - up, right: bar.right + across, bottom: bar.bottom + down }
}

/// Whether the system has to keep a bar out of all pictures. Nobody who works on this computer from elsewhere can see
/// it then, so that happens only if the user wants it, or if it would be in the movie otherwise. While it is dragged
/// nobody knows where it will be in a moment.
pub fn is_hidden(excludes_own_windows: bool, bar: Area, scale: f32, recorded: Area, is_dragged: bool) -> bool {
    excludes_own_windows || is_dragged || seen(bar, scale).shared_with(recorded).is_some()
}

/// Below the area, above it if there is no room, and inside of its lower edge as a last resort. `room` is what the
/// tools for drawing need on the far side.
pub fn beside(size: Size, recorded: Area, work: Area, scale: f32, room: f32) -> Point {
    let limits = work.grown(-pixels(EDGE, scale));
    let middle = recorded.left + recorded.width() / 2;
    let x = (middle - size.width / 2).min(limits.right - size.width).max(limits.left);
    let below = recorded.bottom + pixels(BELOW, scale);
    let above = recorded.top - pixels(ABOVE, scale) - size.height;
    let fits = |room: i32| {
        if below + size.height + room <= limits.bottom {
            Some(below)
        } else {
            (above - room >= limits.top).then_some(above)
        }
    };
    // Without room for the tools there may still be some for the bar itself.
    let y = fits(pixels(room, scale)).or_else(|| fits(0));
    let inside = recorded.bottom.min(limits.bottom) - size.height;
    Point::new(x, y.unwrap_or(inside).max(limits.top))
}

/// In the lower middle of a screen that is recorded as a whole, as long as somebody chooses what is in the movie.
pub fn in_the_middle(size: Size, work: Area, scale: f32) -> Point {
    Point::new(work.left + (work.width() - size.width) / 2, work.bottom - pixels(LOW, scale) - size.height)
}

/// In a lower corner of the same screen while it is recorded: not in that of the camera, and rather not in that of the
/// thumbnails.
pub fn in_the_corner(
    size: Size,
    work: Area,
    scale: f32,
    camera: Option<CameraCorner>,
    thumbnails: ThumbnailSide,
) -> Point {
    let is_left = match camera {
        Some(CameraCorner::BottomLeft) => false,
        Some(CameraCorner::BottomRight) => true,
        _ => thumbnails == ThumbnailSide::Right,
    };
    let edge = pixels(CORNER, scale);
    let x = if is_left { work.left + edge } else { work.right - edge - size.width };
    Point::new(x, work.bottom - edge - size.height)
}

/// Keeps its middle when it gets wider or narrower, and stays on the screen.
pub fn resized(bar: Area, size: Size, work: Area) -> Area {
    let origin = Point::new(bar.left + (bar.width() - size.width) / 2, bar.top);
    Area::new(origin, size).kept_within(work)
}

/// The tools for drawing: on the far side of the bar, as long as there is room.
pub fn next_to(bar: Area, size: Size, side: Side, work: Area, scale: f32) -> Point {
    let gap = pixels(GAP, scale);
    let (above, below) = (bar.top - gap - size.height, bar.bottom + gap);
    let (fits_above, fits_below) = (above >= work.top, below + size.height <= work.bottom);
    let is_below = if side == Side::Below { fits_below || !fits_above } else { !fits_above && fits_below };
    let x = bar.left + (bar.width() - size.width) / 2;
    Point::new(x.min(work.right - size.width).max(work.left), if is_below { below } else { above })
}

/// Away from the area if the bar lies next to it, and otherwise where there is more room.
pub fn far_side(bar: Area, recorded: Area, work: Area) -> Side {
    let (above, below) = (bar.top - work.top, work.bottom - bar.bottom);
    let is_below = if bar.top >= recorded.bottom {
        true
    } else if bar.bottom <= recorded.top {
        false
    } else {
        below > above
    };
    if is_below { Side::Below } else { Side::Above }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WORK: Area = Area { left: 0, top: 0, right: 1920, bottom: 1040 };
    const SIZE: Size = Size { width: 500, height: 36 };

    fn area(left: i32, top: i32, right: i32, bottom: i32) -> Area {
        Area { left, top, right, bottom }
    }

    #[test]
    fn the_bar_is_hidden_only_when_it_has_to_be() {
        let recorded = area(400, 200, 1400, 800);
        let outside = Area::new(beside(SIZE, recorded, WORK, 1.0, 0.0), SIZE);
        // The setting, the place of the bar, whether it is dragged, and what follows.
        for (setting, bar, is_dragged, hidden) in [
            (false, outside, false, false),
            (true, outside, false, true),
            (false, outside, true, true),
            (false, outside.moved(0, -40), false, true),
            (false, outside.moved(0, -40), true, true),
            (false, area(600, 300, 1100, 336), false, true),
            // On another monitor, and right next to the area.
            (false, outside.moved(1920, 0), false, false),
            (false, area(1420, 300, 1920, 336), false, false),
            // Its shadow would fall into the area.
            (false, area(1405, 300, 1905, 336), false, true),
        ] {
            assert_eq!(is_hidden(setting, bar, 1.0, recorded, is_dragged), hidden, "{bar:?}");
        }
    }

    #[test]
    fn it_is_always_hidden_while_the_whole_screen_is_recorded() {
        let screen = area(0, 0, 1920, 1080);
        let corner = in_the_corner(SIZE, WORK, 1.0, None, ThumbnailSide::Right);
        for origin in [in_the_middle(SIZE, WORK, 1.0), corner] {
            assert!(is_hidden(false, Area::new(origin, SIZE), 1.0, screen, false));
        }
    }

    #[test]
    fn wherever_it_finds_room_outside_it_can_be_seen() {
        for scale in [1.0, 1.25, 1.5, 2.0] {
            for recorded in [area(400, 300, 1400, 600), area(400, 500, 1400, 1030), area(0, 200, 300, 500)] {
                let bar = Area::new(beside(SIZE, recorded, WORK, scale, 42.0), SIZE);
                assert!(!is_hidden(false, bar, scale, recorded, false), "{bar:?} next to {recorded:?} at {scale}");
            }
        }
    }

    #[test]
    fn it_goes_where_there_is_room() {
        let place = |recorded, room| beside(SIZE, recorded, WORK, 1.0, room);
        assert_eq!(place(area(500, 200, 900, 600), 42.0), Point::new(450, 616));
        // There would be room below, but not for the tools as well.
        assert_eq!(place(area(500, 400, 900, 960), 42.0), Point::new(450, 344));
        assert_eq!(place(area(500, 30, 900, 960), 42.0), Point::new(450, 976));
        // Nowhere outside, so inside.
        assert_eq!(place(area(0, 0, 1920, 1080), 42.0), Point::new(710, 992));
        // Never beyond the sides.
        assert_eq!(place(area(0, 100, 40, 140), 0.0).x, 12);
        assert_eq!(place(area(1900, 100, 1920, 140), 0.0).x, 1408);
    }

    #[test]
    fn the_corner_is_one_that_nobody_needs() {
        let left = |camera, thumbnails| in_the_corner(SIZE, WORK, 1.0, camera, thumbnails).x < 960;
        assert!(left(None, ThumbnailSide::Right) && !left(None, ThumbnailSide::Left));
        assert!(left(Some(CameraCorner::BottomRight), ThumbnailSide::Left));
        assert!(!left(Some(CameraCorner::BottomLeft), ThumbnailSide::Right));
        assert!(left(Some(CameraCorner::TopLeft), ThumbnailSide::Right), "that one is at the top");
        let corner = in_the_corner(SIZE, WORK, 1.0, None, ThumbnailSide::Right);
        assert_eq!(corner, Point::new(20, 984));
    }

    #[test]
    fn it_keeps_its_middle() {
        let bar = area(450, 616, 950, 652);
        let wider = Size { width: 540, ..SIZE };
        assert_eq!(resized(bar, wider, WORK), area(430, 616, 970, 652));
        assert_eq!(resized(area(0, 616, 500, 652), wider, WORK).left, 0);
    }

    #[test]
    fn everything_else_is_on_the_far_side() {
        let recorded = area(400, 300, 1400, 700);
        assert_eq!(far_side(area(600, 716, 1100, 752), recorded, WORK), Side::Below);
        assert_eq!(far_side(area(600, 244, 1100, 280), recorded, WORK), Side::Above);
        // In the lower part of a screen that is recorded as a whole.
        assert_eq!(far_side(area(600, 964, 1100, 1000), area(0, 0, 1920, 1080), WORK), Side::Above);
        assert_eq!(far_side(area(1420, 310, 1920, 346), recorded, WORK), Side::Below);
    }

    #[test]
    fn the_tools_are_next_to_the_bar() {
        let size = Size { width: 400, height: 36 };
        let bar = area(450, 616, 950, 652);
        assert_eq!(next_to(bar, size, Side::Below, WORK, 1.0), Point::new(500, 660));
        assert_eq!(next_to(bar, size, Side::Above, WORK, 1.0), Point::new(500, 572));
        // There is no room on that side.
        let low = area(450, 990, 950, 1026);
        assert_eq!(next_to(low, size, Side::Below, WORK, 1.0).y, 946);
        assert_eq!(next_to(area(0, 10, 300, 46), size, Side::Above, WORK, 1.0), Point::new(0, 54));
    }
}
