//! Where a translation goes, and what belongs to a part of it. Everything is in pixels of the desktop.

use crate::geometry::{Area, Point, Size};

/// Around a picture in the middle of a monitor, and below it for the bar with its words. In points.
const MARGIN: f64 = 40.0;
pub const BAR_ROOM: f64 = 104.0;
/// Between a part of the picture and what opens next to it, and between that and the sides of the monitor.
const GAP: f64 = 10.0;
const EDGE: f64 = 12.0;

/// Where a translation appears.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spot {
    /// Exactly on the pixels that it is made from.
    Home(Area),
    /// On a picture that is somewhere on the screen, maybe in another size.
    Over(Area),
    /// In the middle of the monitor with the pointer.
    Middle,
}

/// What matters of a monitor here.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ground {
    pub all: Area,
    /// Without the taskbar.
    pub free: Area,
    /// Pixels per point.
    pub scale: f32,
}

impl Ground {
    pub fn pixels(&self, points: f64) -> i32 {
        (points * f64::from(self.scale)).round() as i32
    }

    /// How large a picture is here that has so many pixels, of which `scale` make a point.
    pub fn size_of(&self, pixels: (u32, u32), scale: f64) -> Size {
        let side = |pixels: u32| ((f64::from(pixels) / scale * f64::from(self.scale)).round() as i32).max(1);
        Size { width: side(pixels.0), height: side(pixels.1) }
    }
}

/// The number of the monitor with a point of the desktop, or of the one that is not far from it.
pub fn nearest(grounds: &[Ground], point: Point) -> Option<usize> {
    let distance = |ground: &Ground| {
        let Area { left, top, right, bottom } = ground.all;
        let outside = |at: i32, low: i32, high: i32| i64::from((low - at).max(at - (high - 1)).max(0));
        outside(point.x, left, right).pow(2) + outside(point.y, top, bottom).pow(2)
    };
    (0..grounds.len()).min_by_key(|&index| distance(&grounds[index]))
}

/// The place of a picture with so many pixels, of which `scale` make a point. None only if there is no monitor at all.
pub fn place(spot: Spot, pixels: (u32, u32), scale: f64, grounds: &[Ground], pointer: Point) -> Option<Area> {
    let on = |area: Area| nearest(grounds, area.middle()).map(|index| grounds[index]);
    // The monitor that it was on may be gone by now.
    match spot {
        Spot::Home(home) => {
            let wanted = Area::new(home.origin(), Size { width: pixels.0 as i32, height: pixels.1 as i32 });
            if on(wanted)?.all.shared_with(wanted).is_some() {
                return Some(wanted);
            }
        }
        Spot::Over(below) => {
            let ground = on(below)?;
            let height = f64::from(pixels.1) * f64::from(below.width()) / f64::from(pixels.0);
            let difference = (height - f64::from(below.height())).abs();
            if difference <= 1.0 + 0.02 * f64::from(below.height()) {
                // As wide as that, and as high as the picture then is.
                let wanted = Area { bottom: below.top + (height.round() as i32).max(1), ..below };
                if ground.all.shared_with(wanted).is_some() {
                    return Some(wanted);
                }
            } else {
                // A long capture has another shape than what was there, and may need more room than there is.
                let wanted = Area::new(below.origin(), ground.size_of(pixels, scale));
                if ground.all.shared_with(wanted) == Some(wanted) {
                    return Some(wanted);
                }
            }
        }
        Spot::Middle => {}
    }
    let ground = grounds[nearest(grounds, pointer)?];
    let (margin, room) = (ground.pixels(MARGIN), ground.pixels(BAR_ROOM));
    let free = Area {
        left: ground.free.left + margin,
        top: ground.free.top + margin,
        right: ground.free.right - margin,
        bottom: ground.free.bottom - room,
    };
    let size = fitted(ground.size_of(pixels, scale), free.size());
    let (across, down) = ((free.width() - size.width) / 2, (free.height() - size.height) / 2);
    Some(Area::new(free.origin().moved(across, down), size))
}

/// The same shape, but no larger than the room.
fn fitted(size: Size, room: Size) -> Size {
    let (width, height) = (f64::from(size.width), f64::from(size.height));
    let factor = (f64::from(room.width) / width).min(f64::from(room.height) / height).clamp(0.01, 1.0);
    let side = |length: f64| ((length * factor).round() as i32).max(1);
    Size { width: side(width), height: side(height) }
}

/// Where something goes that gets from one monitor to another: with the same size in points around the same middle, and in
/// sight even if its monitor is gone.
pub fn moved_to(place: Area, from: &Ground, to: &Ground) -> Area {
    let factor = f64::from(to.scale) / f64::from(from.scale);
    let side = |length: i32| ((f64::from(length) * factor).round() as i32).max(1);
    let (size, middle) = (Size { width: side(place.width()), height: side(place.height()) }, place.middle());
    let moved = Area::new(middle.moved(-size.width / 2, -size.height / 2), size);
    // Somebody may have left a part of it beyond the edge, but never all of it.
    if to.all.contains(middle) { moved } else { moved.kept_within(to.free) }
}

/// Right of a part of the picture, left of it, below or above it, wherever there is room first, so that it stays in sight.
pub fn beside(part: Area, size: Size, limits: Area, scale: f32) -> Area {
    let pixels = |points: f64| (points * f64::from(scale)).round() as i32;
    let (gap, edge) = (pixels(GAP), pixels(EDGE));
    let limits = limits.grown(-edge);
    let (right, left) = (part.right + gap, part.left - gap - size.width);
    let (fits_right, fits_left) = (right + size.width <= limits.right, left >= limits.left);
    let (below, above) = (part.bottom + gap, part.top - gap - size.height);
    let origin = if fits_right || fits_left {
        Point::new(if fits_right { right } else { left }, part.top - edge)
    } else {
        Point::new(part.left, if below + size.height <= limits.bottom { below } else { above })
    };
    // The part itself may lie outside.
    Area::new(origin, size).kept_within(limits)
}

/// A block that can be pressed. Its place has the original and the translation in it, in pixels of the picture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Target {
    pub id: u32,
    pub place: screenshot_reading::Area,
}

/// The block at a pixel of the picture. The smallest one counts, as a text may lie within another one. `air` is how far
/// around it still belongs to it.
pub fn target_at(targets: &[Target], pixel: (f32, f32), air: f32) -> Option<u32> {
    let found = targets.iter().filter(|target| target.place.grown(air).contains(pixel));
    found.min_by(|one, other| one.place.content().total_cmp(&other.place.content())).map(|target| target.id)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FIRST: Ground = Ground { all: area(0, 0, 1920, 1080), free: area(0, 0, 1920, 1040), scale: 1.0 };
    const SECOND: Ground = Ground { all: area(1920, 0, 5760, 2160), free: area(1920, 0, 5760, 2080), scale: 2.0 };
    const BOTH: [Ground; 2] = [FIRST, SECOND];
    const POINTER: Point = Point { x: 700, y: 400 };

    const fn area(left: i32, top: i32, right: i32, bottom: i32) -> Area {
        Area { left, top, right, bottom }
    }

    fn placed(spot: Spot, pixels: (u32, u32)) -> Area {
        place(spot, pixels, 1.0, &BOTH, POINTER).unwrap()
    }

    #[test]
    fn it_lies_exactly_on_its_pixels() {
        let home = area(300, 200, 500, 300);
        assert_eq!(placed(Spot::Home(home), (200, 100)), home);
        // A window may have one pixel more than the place that it was clicked at.
        assert_eq!(placed(Spot::Home(home), (201, 100)), area(300, 200, 501, 300));
        // Each pixel stays one, whatever the monitor makes of a point.
        assert_eq!(placed(Spot::Home(area(2000, 10, 2200, 110)), (200, 100)), area(2000, 10, 2200, 110));
    }

    #[test]
    fn on_another_picture_it_is_as_large_as_that() {
        let pinned = area(40, 60, 140, 110);
        assert_eq!(placed(Spot::Over(pinned), (200, 100)), pinned);
        assert_eq!(placed(Spot::Over(area(40, 60, 141, 110)), (200, 100)), area(40, 60, 141, 111));
        // The monitor that it was on is gone.
        let lost = placed(Spot::Over(area(9000, 60, 9100, 110)), (200, 100));
        assert!(FIRST.free.shared_with(lost) == Some(lost) && lost.size() == Size { width: 200, height: 100 });
    }

    #[test]
    fn a_large_picture_from_elsewhere_fits_onto_the_screen() {
        let large = placed(Spot::Middle, (3000, 2000));
        assert_eq!(FIRST.free.shared_with(large), Some(large));
        assert!((f64::from(large.width()) / f64::from(large.height()) - 1.5).abs() < 0.002, "{large:?}");
        assert!((large.middle().x - 960).abs() <= 1 && large.bottom <= 1040 - 104);
        // A small one keeps its size.
        assert_eq!(placed(Spot::Middle, (200, 100)).size(), Size { width: 200, height: 100 });
        let there = place(Spot::Middle, (200, 100), 1.0, &BOTH, Point::new(3000, 500)).unwrap();
        assert_eq!(there.size(), Size { width: 400, height: 200 });
        assert_eq!(place(Spot::Middle, (200, 100), 1.0, &[], POINTER), None);
    }

    #[test]
    fn it_looks_as_large_on_another_monitor() {
        let there = moved_to(area(1900, 100, 2100, 200), &FIRST, &SECOND);
        assert_eq!((there.size(), there.middle()), (Size { width: 400, height: 200 }, Point::new(2000, 150)));
        assert_eq!(moved_to(there, &SECOND, &FIRST).size(), Size { width: 200, height: 100 });
        // The monitor that it was on is gone.
        let back = moved_to(area(4000, 1900, 4400, 2100), &SECOND, &FIRST);
        assert_eq!(FIRST.free.shared_with(back), Some(back));
        assert_eq!(moved_to(area(-80, 100, 120, 200), &FIRST, &FIRST), area(-80, 100, 120, 200));
    }

    /// After scrolling the picture has another shape than the area that it was taken from.
    #[test]
    fn a_long_capture_stays_in_sight() {
        let taken = area(300, 500, 500, 650);
        // There is room for this one where it was taken.
        assert_eq!(placed(Spot::Over(taken), (200, 300)), area(300, 500, 500, 800));
        for pixels in [(200, 700), (200, 9000), (5000, 150)] {
            let place = placed(Spot::Over(taken), pixels);
            assert_eq!(FIRST.free.shared_with(place), Some(place), "{pixels:?}");
            assert!((place.middle().x - 960).abs() <= 1, "{pixels:?}");
        }
    }

    #[test]
    fn what_opens_leaves_the_part_in_sight() {
        let (size, limits) = (Size { width: 320, height: 200 }, FIRST.free);
        let beside = |part: Area| beside(part, size, limits, 1.0);
        assert_eq!(beside(area(500, 300, 900, 340)).origin(), Point::new(910, 288));
        assert_eq!(beside(area(1000, 300, 1700, 340)).origin(), Point::new(670, 288));
        // On neither side.
        assert_eq!(beside(area(100, 300, 1800, 340)).origin(), Point::new(100, 350));
        assert_eq!(beside(area(100, 900, 1800, 1000)).origin(), Point::new(100, 690));
        // Never beyond the edges.
        assert_eq!(beside(area(500, 1000, 900, 1030)).bottom, 1028);
    }

    #[test]
    fn the_smallest_block_is_the_one_that_is_meant() {
        let target = |id: u32, x: f32, width: f32| Target {
            id,
            place: screenshot_reading::Area { x, y: 10.0, width, height: 20.0 },
        };
        let targets = [target(1, 0.0, 300.0), target(2, 100.0, 50.0)];
        let at = |x: f32, y: f32| target_at(&targets, (x, y), 4.0);
        assert_eq!((at(110.0, 20.0), at(50.0, 20.0), at(97.0, 20.0)), (Some(2), Some(1), Some(2)));
        assert_eq!((at(50.0, 33.0), at(50.0, 35.0), at(900.0, 20.0)), (Some(1), None, None));
    }
}
