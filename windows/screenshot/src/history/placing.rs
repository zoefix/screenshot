//! Where captures from the history go on a monitor: nobody knows any more where they came from.

use crate::geometry::{Area, Point, Size};

/// As much of a monitor as an image takes up at most.
const SHARE: f64 = 0.8;

/// The middle of the free part of a monitor. What is too large for it gets smaller. `step` moves every further one a little
/// down and to the right, so that all of them can be seen. Everything is in pixels.
pub fn middle(free: Area, size: (f64, f64), step: i32) -> Area {
    let (width, height) = (size.0.max(1.0), size.1.max(1.0));
    let factor = (f64::from(free.width()) * SHARE / width).min(f64::from(free.height()) * SHARE / height).min(1.0);
    let side = |length: f64| ((length * factor).round() as i32).max(1);
    let size = Size { width: side(width), height: side(height) };
    let corner = Point::new(free.left + (free.width() - size.width) / 2, free.top + (free.height() - size.height) / 2);
    Area::new(corner.moved(step, step), size).kept_within(free)
}

#[cfg(test)]
mod tests {
    use super::*;

    const FREE: Area = Area { left: 1920, top: 0, right: 3840, bottom: 1040 };

    #[test]
    fn goes_to_the_middle_in_its_own_size() {
        assert_eq!(middle(FREE, (400.0, 200.0), 0), Area { left: 2680, top: 420, right: 3080, bottom: 620 });
        assert_eq!(middle(FREE, (400.0, 200.0), 24).origin(), Point::new(2704, 444));
    }

    #[test]
    fn never_covers_everything() {
        let large = middle(FREE, (19_200.0, 1_040.0), 0);
        assert_eq!((large.width(), large.height()), (1536, 83));
        let far = middle(FREE, (400.0, 200.0), 5000);
        assert_eq!((far.right, far.bottom), (FREE.right, FREE.bottom));
        assert_eq!(middle(FREE, (0.0, 0.0), 0).size(), Size { width: 1, height: 1 });
    }
}
