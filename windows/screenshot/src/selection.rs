//! What the pointer and the keyboard do to the selected area. Knows nothing about windows or drawing.

use crate::geometry::{Area, Point};

/// The keys that change what dragging does.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Keys {
    /// Both sides get the same length.
    pub is_square: bool,
    /// The middle stays where the pointer went down.
    pub is_centered: bool,
    /// The area moves instead of growing.
    pub is_moving: bool,
}

/// The sides of the area that follow the pointer: -1 is left or top, 1 right or bottom, 0 none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Handle {
    pub across: i8,
    pub down: i8,
}

/// What lies under the pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// Pressing here begins a new area.
    Outside,
    Inside,
    Handle(Handle),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    /// Nothing is selected yet, but there may be something under the pointer that would be.
    Aiming {
        candidate: Option<Area>,
    },
    /// The pointer is down. Until it has moved far enough, letting go of it takes the candidate.
    Drawing {
        from: Point,
        to: Point,
        is_meant: bool,
        keys: Keys,
        candidate: Option<Area>,
    },
    Chosen {
        area: Area,
    },
    Moving {
        area: Area,
        from: Point,
        to: Point,
    },
    Resizing {
        area: Area,
        handle: Handle,
        from: Point,
        to: Point,
    },
}

#[derive(Debug, Clone, Copy)]
pub struct Selection {
    /// The monitor.
    bounds: Area,
    /// How far the pointer has to move until that is no click any more.
    threshold: i32,
    state: State,
}

impl Handle {
    pub const ALL: [Self; 8] = [
        Self { across: -1, down: -1 },
        Self { across: 0, down: -1 },
        Self { across: 1, down: -1 },
        Self { across: 1, down: 0 },
        Self { across: 1, down: 1 },
        Self { across: 0, down: 1 },
        Self { across: -1, down: 1 },
        Self { across: -1, down: 0 },
    ];

    /// Where it sits. `inset` is how far a corner lies inside of the area.
    pub fn position(self, area: Area, inset: i32) -> Point {
        let inset = if self.across != 0 && self.down != 0 { inset } else { 0 };
        let along = |step: i8, low: i32, high: i32| match step {
            -1 => low + inset,
            1 => high - inset,
            _ => low + (high - low) / 2,
        };
        Point { x: along(self.across, area.left, area.right), y: along(self.down, area.top, area.bottom) }
    }

    fn pulled(self, area: Area, dx: i32, dy: i32, bounds: Area) -> Area {
        let Area { mut left, mut top, mut right, mut bottom } = area;
        match self.across {
            -1 => left = (left + dx).clamp(bounds.left, bounds.right),
            1 => right = (right + dx).clamp(bounds.left, bounds.right),
            _ => {}
        }
        match self.down {
            -1 => top = (top + dy).clamp(bounds.top, bounds.bottom),
            1 => bottom = (bottom + dy).clamp(bounds.top, bounds.bottom),
            _ => {}
        }
        // A side that was pulled beyond the opposite one becomes that one.
        let pulled = Area::between(Point::new(left, top), Point::new(right, bottom));
        Area { right: pulled.right.max(pulled.left + 1), bottom: pulled.bottom.max(pulled.top + 1), ..pulled }
            .kept_within(bounds)
    }
}

/// What somebody types for the size: `1280x720`, or `16:9` for the shape.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Typed {
    Size(i32, i32),
    /// Width divided by height.
    Shape(f64),
}

impl Typed {
    /// The most that anybody has to type.
    pub const LONGEST: usize = 11;

    pub fn is_part(letter: char) -> bool {
        letter.is_ascii_digit() || "xX*:".contains(letter) || letter == '×' || letter == ' '
    }

    pub fn read(text: &str) -> Option<Self> {
        let number = |text: &str| text.trim().parse::<i32>().ok().filter(|number| *number > 0);
        let both = |(first, second)| number(first).zip(number(second));
        if let Some((width, height)) = text.split_once(':').and_then(both) {
            return Some(Self::Shape(f64::from(width) / f64::from(height)));
        }
        text.split_once(['x', 'X', '*', '×']).and_then(both).map(|(width, height)| Self::Size(width, height))
    }
}

impl Selection {
    pub fn new(bounds: Area, threshold: i32) -> Self {
        Self { bounds, threshold, state: State::Aiming { candidate: None } }
    }

    /// The area as it is now, whether it is being drawn or finished.
    pub fn area(&self) -> Option<Area> {
        match self.state {
            State::Aiming { .. } | State::Drawing { is_meant: false, .. } => None,
            State::Drawing { from, to, keys, .. } => Some(self.drawn(from, to, keys)),
            State::Chosen { area } => Some(area),
            State::Moving { area, from, to } => Some(area.moved(to.x - from.x, to.y - from.y).kept_within(self.bounds)),
            State::Resizing { area, handle, from, to } => {
                Some(handle.pulled(area, to.x - from.x, to.y - from.y, self.bounds))
            }
        }
    }

    /// What a click would select.
    pub fn candidate(&self) -> Option<Area> {
        match self.state {
            State::Aiming { candidate } | State::Drawing { is_meant: false, candidate, .. } => candidate,
            _ => None,
        }
    }

    /// Whether there is an area and the pointer is not changing it.
    pub fn is_chosen(&self) -> bool {
        matches!(self.state, State::Chosen { .. })
    }

    /// Whether the area is moved or resized as a whole, which is no time to look at single pixels.
    pub fn is_moving(&self) -> bool {
        matches!(self.state, State::Moving { .. })
    }

    pub fn aim(&mut self, candidate: Option<Area>) {
        if let State::Aiming { candidate: current } = &mut self.state {
            *current = candidate.and_then(|area| area.shared_with(self.bounds));
        }
    }

    /// What lies at a point. Handles reach as far as `reach` and count only when there is a finished area.
    pub fn place(&self, at: Point, reach: i32, inset: i32) -> Place {
        let State::Chosen { area } = self.state else { return Place::Outside };
        let handle = Handle::ALL.into_iter().find(|handle| {
            let position = handle.position(area, inset);
            (position.x - at.x).abs() <= reach && (position.y - at.y).abs() <= reach
        });
        match handle {
            Some(handle) => Place::Handle(handle),
            None if area.contains(at) => Place::Inside,
            None => Place::Outside,
        }
    }

    pub fn press(&mut self, at: Point, place: Place) {
        let at = at.within(self.bounds);
        self.state = match (self.state, place) {
            (State::Chosen { area }, Place::Inside) => State::Moving { area, from: at, to: at },
            (State::Chosen { area }, Place::Handle(handle)) => State::Resizing { area, handle, from: at, to: at },
            (state, _) => {
                let candidate = if let State::Aiming { candidate } = state { candidate } else { None };
                State::Drawing { from: at, to: at, is_meant: false, keys: Keys::default(), candidate }
            }
        };
    }

    pub fn drag(&mut self, at: Point, new_keys: Keys) {
        let at = at.within(self.bounds);
        match &mut self.state {
            State::Drawing { from, to, is_meant, keys, .. } => {
                if new_keys.is_moving && *is_meant {
                    let wanted = Area::between(*from, *to).moved(at.x - to.x, at.y - to.y).kept_within(self.bounds);
                    let current = Area::between(*from, *to);
                    let (dx, dy) = (wanted.left - current.left, wanted.top - current.top);
                    (*from, *to) = (from.moved(dx, dy), to.moved(dx, dy));
                } else {
                    *to = at;
                    *is_meant |= (at.x - from.x).abs().max((at.y - from.y).abs()) > self.threshold;
                }
                *keys = new_keys;
            }
            State::Moving { to, .. } | State::Resizing { to, .. } => *to = at,
            State::Aiming { .. } | State::Chosen { .. } => {}
        }
    }

    pub fn release(&mut self) {
        self.state = match (self.state, self.area()) {
            (State::Aiming { .. }, _) => return,
            (_, Some(area)) if !area.is_empty() => State::Chosen { area },
            (State::Drawing { candidate: Some(area), .. }, _) => State::Chosen { area },
            _ => State::Aiming { candidate: None },
        };
    }

    pub fn select(&mut self, area: Area) {
        if let Some(area) = area.shared_with(self.bounds) {
            self.state = State::Chosen { area };
        }
    }

    /// Gives a finished area another size, as far as the monitor allows. Its top left corner stays if it can.
    pub fn resize(&mut self, wanted: Typed) {
        if let State::Chosen { area } = &mut self.state {
            let (width, height) = match wanted {
                Typed::Size(width, height) => (width.min(self.bounds.width()), height.min(self.bounds.height())),
                Typed::Shape(shape) => {
                    let (most_wide, most_high) = (f64::from(self.bounds.width()), f64::from(self.bounds.height()));
                    let width = f64::from(area.width()).min(most_high * shape).min(most_wide);
                    ((width.round() as i32).max(1), ((width / shape).round() as i32).max(1))
                }
            };
            *area = Area { right: area.left + width, bottom: area.top + height, ..*area }.kept_within(self.bounds);
        }
    }

    /// Moves a finished area, which stays on the monitor.
    pub fn nudge(&mut self, dx: i32, dy: i32) {
        if let State::Chosen { area } = &mut self.state {
            *area = area.moved(dx, dy).kept_within(self.bounds);
        }
    }

    /// Moves the right and the bottom side of a finished area.
    pub fn stretch(&mut self, dx: i32, dy: i32) {
        if let State::Chosen { area } = &mut self.state {
            area.right = (area.right + dx).clamp(area.left + 1, self.bounds.right);
            area.bottom = (area.bottom + dy).clamp(area.top + 1, self.bounds.bottom);
        }
    }

    fn drawn(&self, from: Point, to: Point, keys: Keys) -> Area {
        let (mut dx, mut dy) = (to.x - from.x, to.y - from.y);
        // As far as the monitor reaches in the direction of the pointer, and in both directions when the middle stays.
        let room = |step: i32, at: i32, low: i32, high: i32| {
            let (ahead, back) = if step < 0 { (at - low, high - at) } else { (high - at, at - low) };
            if keys.is_centered { ahead.min(back) } else { ahead }
        };
        let across = room(dx, from.x, self.bounds.left, self.bounds.right);
        let down = room(dy, from.y, self.bounds.top, self.bounds.bottom);
        if keys.is_square {
            let side = dx.abs().max(dy.abs()).min(across).min(down);
            (dx, dy) = (if dx < 0 { -side } else { side }, if dy < 0 { -side } else { side });
        } else {
            (dx, dy) = (dx.clamp(-across, across), dy.clamp(-down, down));
        }
        let start = if keys.is_centered { from.moved(-dx, -dy) } else { from };
        Area::between(start, from.moved(dx, dy))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOUNDS: Area = Area { left: 0, top: 0, right: 1000, bottom: 600 };
    const NONE: Keys = Keys { is_square: false, is_centered: false, is_moving: false };

    fn at(x: i32, y: i32) -> Point {
        Point::new(x, y)
    }

    fn area(left: i32, top: i32, right: i32, bottom: i32) -> Area {
        Area { left, top, right, bottom }
    }

    fn drawn(from: Point, to: Point, keys: Keys) -> Selection {
        let mut selection = Selection::new(BOUNDS, 3);
        selection.press(from, Place::Outside);
        selection.drag(to, keys);
        selection
    }

    #[test]
    fn dragging_selects_and_a_twitch_does_not() {
        let mut selection = drawn(at(100, 100), at(102, 101), NONE);
        assert_eq!(selection.area(), None);
        selection.drag(at(300, 250), NONE);
        assert_eq!(selection.area(), Some(area(100, 100, 300, 250)));
        assert!(!selection.is_chosen());
        // Once it was meant, it can become as small as it likes.
        selection.drag(at(101, 101), NONE);
        selection.release();
        assert!(selection.is_chosen());
        assert_eq!(selection.area(), Some(area(100, 100, 101, 101)));
    }

    #[test]
    fn a_click_takes_what_is_under_the_pointer() {
        let mut selection = Selection::new(BOUNDS, 3);
        selection.aim(Some(area(-50, 20, 400, 300)));
        assert_eq!(selection.candidate(), Some(area(0, 20, 400, 300)));
        selection.press(at(200, 200), Place::Outside);
        selection.release();
        assert_eq!(selection.area(), Some(area(0, 20, 400, 300)));

        let mut nothing = Selection::new(BOUNDS, 3);
        nothing.press(at(200, 200), Place::Outside);
        nothing.release();
        assert_eq!(nothing.area(), None);
    }

    #[test]
    fn keys_change_the_shape_while_drawing() {
        let square = Keys { is_square: true, ..NONE };
        assert_eq!(drawn(at(100, 100), at(180, 150), square).area(), Some(area(100, 100, 180, 180)));
        assert_eq!(drawn(at(100, 100), at(20, 70), square).area(), Some(area(20, 20, 100, 100)));
        // It stays a square where the monitor ends.
        assert_eq!(drawn(at(900, 100), at(1000, 500), square).area(), Some(area(900, 100, 1000, 200)));

        let centered = Keys { is_centered: true, ..NONE };
        assert_eq!(drawn(at(100, 100), at(150, 120), centered).area(), Some(area(50, 80, 150, 120)));
        assert_eq!(drawn(at(30, 100), at(150, 120), centered).area(), Some(area(0, 80, 60, 120)));
    }

    #[test]
    fn the_area_moves_while_the_key_is_down() {
        let mut selection = drawn(at(100, 100), at(200, 200), NONE);
        let moving = Keys { is_moving: true, ..NONE };
        selection.drag(at(250, 220), moving);
        assert_eq!(selection.area(), Some(area(150, 120, 250, 220)));
        // Not beyond the edge, and afterwards it grows on from there.
        selection.drag(at(1000, 220), moving);
        assert_eq!(selection.area(), Some(area(900, 120, 1000, 220)));
        selection.drag(at(950, 300), NONE);
        assert_eq!(selection.area(), Some(area(900, 120, 950, 300)));
    }

    #[test]
    fn a_finished_area_can_be_moved_and_pulled() {
        let mut selection = Selection::new(BOUNDS, 3);
        selection.select(area(100, 100, 300, 200));
        assert_eq!(selection.place(at(200, 150), 12, 0), Place::Inside);
        assert_eq!(selection.place(at(50, 50), 12, 0), Place::Outside);
        let corner = selection.place(at(305, 195), 12, 0);
        assert_eq!(corner, Place::Handle(Handle { across: 1, down: 1 }));

        selection.press(at(300, 200), corner);
        selection.drag(at(350, 260), NONE);
        assert_eq!(selection.area(), Some(area(100, 100, 350, 260)));
        // Beyond the opposite corner the area turns over.
        selection.drag(at(50, 40), NONE);
        assert_eq!(selection.area(), Some(area(50, 40, 100, 100)));
        selection.release();

        selection.press(at(70, 70), Place::Inside);
        selection.drag(at(0, 0), NONE);
        assert_eq!(selection.area(), Some(area(0, 0, 50, 60)));
        selection.release();
        assert!(selection.is_chosen());
    }

    #[test]
    fn arrows_never_leave_the_monitor() {
        let mut selection = Selection::new(BOUNDS, 3);
        selection.nudge(1, 1);
        assert_eq!(selection.area(), None);
        selection.select(area(990, 0, 1000, 10));
        selection.nudge(10, -10);
        assert_eq!(selection.area(), Some(area(990, 0, 1000, 10)));
        selection.stretch(5, -50);
        assert_eq!(selection.area(), Some(area(990, 0, 1000, 1)));
    }

    #[test]
    fn a_pulled_side_never_makes_the_area_empty() {
        let handle = Handle { across: -1, down: 0 };
        assert_eq!(handle.pulled(area(100, 100, 300, 200), 200, 0, BOUNDS), area(300, 100, 301, 200));
        assert_eq!(handle.pulled(area(900, 100, 1000, 200), 100, 0, BOUNDS), area(999, 100, 1000, 200));
    }
}
