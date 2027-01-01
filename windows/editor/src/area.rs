//! An area that somebody moves and resizes within an image. Knows nothing about windows or drawing.

use screenshot_model::{MarkArea, MarkPoint};

/// The sides of the area that follow the pointer: -1 is left or top, 1 right or bottom, 0 none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Handle {
    pub across: i8,
    pub down: i8,
}

const CORNERS: [Handle; 4] = [
    Handle { across: -1, down: -1 },
    Handle { across: 1, down: -1 },
    Handle { across: 1, down: 1 },
    Handle { across: -1, down: 1 },
];

/// The keys that change what dragging does.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Keys {
    pub keeps_shape: bool,
    /// The middle stays where it is.
    pub is_centered: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Drag {
    Moving { grip: MarkPoint, original: MarkArea },
    Resizing { handle: Handle, original: MarkArea },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    bounds: MarkArea,
    area: MarkArea,
    drag: Option<Drag>,
}

fn right(area: &MarkArea) -> f64 {
    area.x + area.width
}

fn bottom(area: &MarkArea) -> f64 {
    area.y + area.height
}

fn contains(area: &MarkArea, at: MarkPoint) -> bool {
    (area.x..=right(area)).contains(&at.x) && (area.y..=bottom(area)).contains(&at.y)
}

/// What both have in common.
fn shared(one: &MarkArea, other: &MarkArea) -> Option<MarkArea> {
    let (x, y) = (one.x.max(other.x), one.y.max(other.y));
    let (width, height) = (right(one).min(right(other)) - x, bottom(one).min(bottom(other)) - y);
    (width > 0.0 && height > 0.0).then_some(MarkArea { x, y, width, height })
}

impl Frame {
    pub fn new(area: MarkArea, bounds: MarkArea) -> Self {
        Self { bounds, area: shared(&area, &bounds).unwrap_or(bounds), drag: None }
    }

    pub fn area(&self) -> MarkArea {
        self.area
    }

    pub fn bounds(&self) -> MarkArea {
        self.bounds
    }

    pub fn is_moving(&self) -> bool {
        matches!(self.drag, Some(Drag::Moving { .. }))
    }

    pub fn select(&mut self, area: MarkArea) {
        if let Some(area) = shared(&area, &self.bounds) {
            self.area = area;
        }
        self.drag = None;
    }

    /// Corners first, and then the sides. In a tiny area the sides leave room for moving it.
    pub fn handle(&self, at: MarkPoint, reach: f64) -> Option<Handle> {
        let area = &self.area;
        let corner = CORNERS.into_iter().find(|handle| {
            let x = if handle.across < 0 { area.x } else { right(area) };
            let y = if handle.down < 0 { area.y } else { bottom(area) };
            (at.x - x).hypot(at.y - y) <= reach
        });
        if corner.is_some() {
            return corner;
        }
        let near = reach / 2.0;
        let around =
            MarkArea { x: area.x - near, y: area.y - near, width: area.width + reach, height: area.height + reach };
        if !contains(&around, at) {
            return None;
        }
        let limit = near.min(area.width.min(area.height) / 4.0);
        [
            (Handle { across: -1, down: 0 }, (at.x - area.x).abs()),
            (Handle { across: 1, down: 0 }, (at.x - right(area)).abs()),
            (Handle { across: 0, down: -1 }, (at.y - area.y).abs()),
            (Handle { across: 0, down: 1 }, (at.y - bottom(area)).abs()),
        ]
        .into_iter()
        .filter(|(_, distance)| *distance <= limit)
        .min_by(|one, other| one.1.total_cmp(&other.1))
        .map(|(handle, _)| handle)
    }

    /// Returns false outside of the area.
    pub fn press(&mut self, at: MarkPoint, reach: f64) -> bool {
        let original = self.area;
        self.drag = match self.handle(at, reach) {
            Some(handle) => Some(Drag::Resizing { handle, original }),
            None => contains(&original, at).then_some(Drag::Moving { grip: at, original }),
        };
        self.drag.is_some()
    }

    pub fn drag(&mut self, to: MarkPoint, keys: Keys) {
        let bounds = self.bounds;
        let to = MarkPoint { x: to.x.clamp(bounds.x, right(&bounds)), y: to.y.clamp(bounds.y, bottom(&bounds)) };
        match self.drag {
            Some(Drag::Moving { grip, original }) => self.area = self.moved(original, to.x - grip.x, to.y - grip.y),
            Some(Drag::Resizing { handle, original }) => {
                if let Some(area) = self.resized(original, handle, to, keys) {
                    self.area = area;
                }
            }
            None => {}
        }
    }

    pub fn release(&mut self) {
        self.drag = None;
    }

    pub fn nudge(&mut self, dx: f64, dy: f64) {
        self.area = self.moved(self.area, dx, dy);
    }

    /// Moves the right and the bottom side.
    pub fn grow(&mut self, dx: f64, dy: f64, least: f64) {
        let most = (right(&self.bounds) - self.area.x, bottom(&self.bounds) - self.area.y);
        self.area.width = (self.area.width + dx).min(most.0).max(least);
        self.area.height = (self.area.height + dy).min(most.1).max(least);
    }

    fn moved(&self, area: MarkArea, dx: f64, dy: f64) -> MarkArea {
        let within = |at: f64, low: f64, high: f64| at.min(high).max(low);
        let bounds = &self.bounds;
        MarkArea {
            x: within(area.x + dx, bounds.x, right(bounds) - area.width),
            y: within(area.y + dy, bounds.y, bottom(bounds) - area.height),
            ..area
        }
    }

    fn resized(&self, original: MarkArea, handle: Handle, to: MarkPoint, keys: Keys) -> Option<MarkArea> {
        let middle = (original.x + original.width / 2.0, original.y + original.height / 2.0);
        // The side that is pulled, and the one that stays or goes the other way.
        let along = |step: i8, low: f64, high: f64, to: f64, middle: f64| match step {
            -1 => (to, if keys.is_centered { 2.0 * middle - to } else { high }),
            1 => (if keys.is_centered { 2.0 * middle - to } else { low }, to),
            _ => (low, high),
        };
        let (left, right_side) = along(handle.across, original.x, right(&original), to.x, middle.0);
        let (top, bottom_side) = along(handle.down, original.y, bottom(&original), to.y, middle.1);
        let area = MarkArea {
            x: left.min(right_side),
            y: top.min(bottom_side),
            width: (right_side - left).abs(),
            height: (bottom_side - top).abs(),
        };
        if !keys.keeps_shape || original.width <= 0.0 || original.height <= 0.0 {
            return shared(&area, &self.bounds);
        }
        let area = shaped(area, original.width / original.height, handle);
        let anchor = |step: i8| if keys.is_centered { 0.5 } else { [1.0, 0.5, 0.0][(step + 1) as usize] };
        self.fitted(area, (anchor(handle.across), anchor(handle.down)))
    }

    /// Makes the area as much smaller as it takes to be inside of the bounds without another shape. `anchor` is the point of
    /// it that stays where it is, as a share.
    fn fitted(&self, area: MarkArea, anchor: (f64, f64)) -> Option<MarkArea> {
        let fixed = (area.x + area.width * anchor.0, area.y + area.height * anchor.1);
        let share = |low: f64, high: f64, length: f64, part: f64| {
            let before = if part > 0.0 { low / (length * part) } else { f64::INFINITY };
            let after = if part < 1.0 { high / (length * (1.0 - part)) } else { f64::INFINITY };
            if length > 0.0 { before.min(after).max(0.0) } else { 1.0 }
        };
        let bounds = &self.bounds;
        let factor = share(fixed.0 - bounds.x, right(bounds) - fixed.0, area.width, anchor.0)
            .min(share(fixed.1 - bounds.y, bottom(bounds) - fixed.1, area.height, anchor.1))
            .min(1.0);
        let (width, height) = (area.width * factor, area.height * factor);
        let (x, y) = (fixed.0 - width * anchor.0, fixed.1 - height * anchor.1);
        shared(&MarkArea { x, y, width, height }, bounds)
    }
}

/// The same area with a shape, which is its width divided by its height. The side opposite of the handle stays.
fn shaped(area: MarkArea, shape: f64, handle: Handle) -> MarkArea {
    let MarkArea { mut width, mut height, .. } = area;
    match (handle.across, handle.down) {
        (_, 0) => height = width / shape,
        (0, _) => width = height * shape,
        _ if width / shape > height => height = width / shape,
        _ => width = height * shape,
    }
    let along = |step: i8, low: f64, old: f64, new: f64| match step {
        -1 => low + old - new,
        1 => low,
        _ => low + (old - new) / 2.0,
    };
    MarkArea {
        x: along(handle.across, area.x, area.width, width),
        y: along(handle.down, area.y, area.height, height),
        width,
        height,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOUNDS: MarkArea = MarkArea { x: 0.0, y: 0.0, width: 200.0, height: 100.0 };
    const REACH: f64 = 8.0;

    fn area(x: f64, y: f64, width: f64, height: f64) -> MarkArea {
        MarkArea { x, y, width, height }
    }

    fn at(x: f64, y: f64) -> MarkPoint {
        MarkPoint { x, y }
    }

    fn pulled(from: MarkPoint, to: MarkPoint, keys: Keys) -> MarkArea {
        let mut frame = Frame::new(area(50.0, 20.0, 80.0, 40.0), BOUNDS);
        assert!(frame.press(from, REACH));
        frame.drag(to, keys);
        frame.release();
        frame.area()
    }

    #[test]
    fn moves_as_far_as_there_is_room() {
        assert_eq!(pulled(at(90.0, 40.0), at(100.0, 45.0), Keys::default()), area(60.0, 25.0, 80.0, 40.0));
        assert_eq!(pulled(at(90.0, 40.0), at(500.0, -50.0), Keys::default()), area(120.0, 0.0, 80.0, 40.0));
    }

    #[test]
    fn corners_and_sides_can_be_pulled() {
        assert_eq!(pulled(at(130.0, 60.0), at(150.0, 90.0), Keys::default()), area(50.0, 20.0, 100.0, 70.0));
        assert_eq!(pulled(at(51.0, 40.0), at(30.0, 70.0), Keys::default()), area(30.0, 20.0, 100.0, 40.0));
        // Beyond the other side.
        assert_eq!(pulled(at(50.0, 40.0), at(140.0, 40.0), Keys::default()), area(130.0, 20.0, 10.0, 40.0));
        assert!(!Frame::new(area(50.0, 20.0, 80.0, 40.0), BOUNDS).press(at(10.0, 10.0), REACH));
    }

    #[test]
    fn keeps_its_shape_or_its_middle() {
        let shape = Keys { keeps_shape: true, ..Keys::default() };
        assert_eq!(pulled(at(130.0, 60.0), at(170.0, 60.0), shape), area(50.0, 20.0, 120.0, 60.0));
        // There is no room for more in the direction of the pointer.
        let wide = pulled(at(130.0, 60.0), at(200.0, 100.0), shape);
        assert_eq!((wide.width / wide.height, wide.x + wide.width), (2.0, 200.0));
        let middle = Keys { is_centered: true, ..Keys::default() };
        assert_eq!(pulled(at(130.0, 40.0), at(140.0, 40.0), middle), area(40.0, 20.0, 100.0, 40.0));
    }

    #[test]
    fn grows_by_steps() {
        let mut frame = Frame::new(area(50.0, 20.0, 80.0, 40.0), BOUNDS);
        frame.grow(-200.0, 500.0, 1.0);
        assert_eq!(frame.area(), area(50.0, 20.0, 1.0, 80.0));
        frame.nudge(-500.0, -500.0);
        assert_eq!(frame.area(), area(0.0, 0.0, 1.0, 80.0));
    }
}
