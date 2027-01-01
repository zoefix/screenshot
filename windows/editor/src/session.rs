//! A capture while somebody works on it: what was captured, what has been done to it, and what is just being chosen.

use std::fmt;

use screenshot_image::{Image, text_line_at};
use screenshot_marks::{Command, Controller, Cursor, Effect, Hint, Measure, Styles};
use screenshot_model::{MarkArea, MarkDocument, MarkPoint};
use screenshot_output::Shot;

use crate::area::Keys;
use crate::crop::{Crop, Ratio};
use crate::turn::turned;

pub struct Session {
    pub controller: Controller,
    /// As it was captured.
    original: Shot,
    /// Turned the way the document wants it, if it does.
    turned: Option<Shot>,
    turn: (u32, bool),
    /// Goes up with every other picture.
    version: u32,
    crop: Option<Crop>,
    has_changes: bool,
}

impl fmt::Debug for Session {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Session").field("turn", &self.turn).finish_non_exhaustive()
    }
}

/// What the pointer looks like. The marks have words of their own for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pointer {
    Plain,
    Marks(Cursor),
    Grab,
    Grabbing,
    /// The sides that follow: -1 is left or top, 1 right or bottom, 0 none.
    Resize(i8, i8),
}

impl Session {
    /// `marks` are those that the history has, if there are any. What makes no sense counts as none.
    pub fn new(original: Shot, marks: Option<&str>, styles: Styles) -> Self {
        let (width, height) = (f64::from(original.width) / original.scale, f64::from(original.height) / original.scale);
        let stored = marks.and_then(|marks| MarkDocument::from_json(marks).ok());
        let document = stored
            .filter(|document| document.frame().is_some())
            .unwrap_or_else(|| MarkDocument::for_picture(width, height));
        let controller = Controller::new(document, styles);
        let mut session =
            Self { controller, original, turned: None, turn: (0, false), version: 0, crop: None, has_changes: false };
        session.turn_picture();
        session
    }

    // MARK: Picture

    pub fn original(&self) -> &Shot {
        &self.original
    }

    /// The captured picture as it is shown now.
    pub fn picture(&self) -> &Shot {
        self.turned.as_ref().unwrap_or(&self.original)
    }

    pub fn version(&self) -> u32 {
        self.version
    }

    /// Everything there is, as it would be without cropping, in points.
    pub fn full_area(&self) -> MarkArea {
        let picture = self.picture();
        let side = |pixels: u32| f64::from(pixels) / picture.scale;
        MarkArea { x: 0.0, y: 0.0, width: side(picture.width), height: side(picture.height) }
    }

    /// The part that is left.
    pub fn area(&self) -> MarkArea {
        self.controller.document.frame().map_or_else(|| self.full_area(), |frame| frame.crop)
    }

    /// What is on the screen: while somebody is cropping, everything.
    pub fn shown_area(&self) -> MarkArea {
        if self.crop.is_some() { self.full_area() } else { self.area() }
    }

    /// Neither turned, flipped nor cropped.
    pub fn is_untouched(&self) -> bool {
        let (area, full) = (self.area(), self.full_area());
        self.turn == (0, false) && (area.width - full.width).abs() < 0.01 && (area.height - full.height).abs() < 0.01
    }

    /// The corners are those of the window that it was captured from.
    pub fn is_shaped(&self) -> bool {
        self.original.is_shaped && self.is_untouched() && self.crop.is_none()
    }

    /// The size of what is left, in pixels.
    pub fn pixels(&self) -> (u32, u32) {
        let (area, scale) = (self.area(), self.original.scale);
        ((area.width * scale).round() as u32, (area.height * scale).round() as u32)
    }

    fn turn_picture(&mut self) {
        let wanted = self.controller.document.frame().map_or((0, false), |frame| (frame.turns % 4, frame.flipped));
        if wanted != self.turn {
            self.turn = wanted;
            self.turned = (wanted != (0, false)).then(|| turned(&self.original, wanted.0, wanted.1));
            self.version += 1;
        }
    }

    // MARK: Changes

    /// Whether something has to be written, and from now on it has been.
    pub fn take_changes(&mut self) -> bool {
        std::mem::take(&mut self.has_changes)
    }

    /// It could not be written.
    pub fn give_back_changes(&mut self) {
        self.has_changes = true;
    }

    /// Nothing when there is nothing to keep.
    pub fn marks(&self) -> Option<String> {
        let document = &self.controller.document;
        (!document.is_empty() || !self.is_untouched()).then(|| document.to_json())
    }

    fn changed(&mut self, effect: Effect) -> Effect {
        if effect.is_changed {
            self.turn_picture();
            self.has_changes = true;
        }
        effect
    }

    pub fn rotate(&mut self) {
        self.controller.document.rotate();
        self.changed(Effect { is_changed: true, types: None });
    }

    pub fn flip(&mut self) {
        self.controller.document.flip();
        self.changed(Effect { is_changed: true, types: None });
    }

    /// What `change` does to the marks counts as a change of the capture.
    pub fn change(&mut self, change: impl FnOnce(&mut Controller) -> Effect) -> Effect {
        let effect = change(&mut self.controller);
        self.changed(effect)
    }

    /// Covers places of the finished picture, which are in its pixels. That one begins where this one was cropped.
    pub fn cover(&mut self, places: &[MarkArea]) -> Effect {
        let (area, scale) = (self.area(), self.original.scale);
        // There is no half of a pixel, so the finished picture begins with a whole one.
        let (left, top) = ((area.x * scale).round(), (area.y * scale).round());
        let place = |place: &MarkArea| MarkArea {
            x: (left + place.x) / scale,
            y: (top + place.y) / scale,
            width: place.width / scale,
            height: place.height / scale,
        };
        let places: Vec<MarkArea> = places.iter().map(place).collect();
        self.change(|controller| controller.cover(&places))
    }

    pub fn perform(&mut self, command: Command, measure: &impl Measure) -> Option<Effect> {
        let room = self.area();
        let effect = self.controller.perform(command, room, measure)?;
        Some(self.changed(effect))
    }

    // MARK: Cropping

    pub fn crop(&self) -> Option<&Crop> {
        self.crop.as_ref()
    }

    pub fn begin_cropping(&mut self) {
        if self.crop.is_none() {
            self.controller.choose(None);
            self.crop = Some(Crop::new(self.area(), self.full_area(), self.original.scale));
        }
    }

    pub fn choose_ratio(&mut self, ratio: Ratio) {
        if let Some(crop) = &mut self.crop {
            crop.choose(ratio);
        }
    }

    pub fn reset_crop(&mut self) {
        if let Some(crop) = &mut self.crop {
            crop.reset();
        }
    }

    /// In pixels: moves what is left, or its right and bottom side.
    pub fn adjust_crop(&mut self, dx: f64, dy: f64, grows: bool) {
        match &mut self.crop {
            Some(crop) if grows => crop.grow(dx, dy),
            Some(crop) => crop.nudge(dx, dy),
            None => {}
        }
    }

    pub fn end_cropping(&mut self, applies: bool) {
        if let Some(crop) = self.crop.take().filter(|crop| applies && crop.area() != self.area()) {
            self.controller.document.crop(crop.area());
            self.changed(Effect { is_changed: true, types: None });
        }
    }

    // MARK: Pointer

    /// `reach` is how near something the pointer has to be, in points of the image.
    pub fn press(&mut self, at: MarkPoint, clicks: u32, reach: f64) -> Effect {
        if let Some(crop) = &mut self.crop {
            crop.press(at, reach * 1.5);
            return Effect::default();
        }
        self.controller.reach = reach;
        let picture = self.turned.as_ref().unwrap_or(&self.original);
        let effect = self.controller.press(at, clicks, || Hint { text_line: text_line(picture, at) });
        effect.unwrap_or_default()
    }

    pub fn drag(&mut self, to: MarkPoint, keys: Keys) -> Effect {
        if let Some(crop) = &mut self.crop {
            crop.drag(to, keys);
            return Effect { is_changed: true, types: None };
        }
        self.controller.drag(to, keys.keeps_shape, keys.is_centered)
    }

    pub fn release(&mut self, measure: &impl Measure) -> Effect {
        if let Some(crop) = &mut self.crop {
            crop.release();
            return Effect { is_changed: true, types: None };
        }
        let effect = self.controller.release(measure);
        self.changed(effect)
    }

    pub fn pointer(&self, at: MarkPoint, reach: f64) -> Pointer {
        if let Some(crop) = &self.crop {
            return match crop.handle(at, reach * 1.5) {
                _ if crop.is_moving() => Pointer::Grabbing,
                Some(handle) => Pointer::Resize(handle.across, handle.down),
                None if contains(&crop.area(), at) => Pointer::Grab,
                None => Pointer::Plain,
            };
        }
        let cursor = self.controller.cursor(at).filter(|_| contains(&self.area(), at) || self.controller.is_pressed());
        cursor.map_or(Pointer::Plain, Pointer::Marks)
    }
}

fn contains(area: &MarkArea, at: MarkPoint) -> bool {
    (area.x..=area.x + area.width).contains(&at.x) && (area.y..=area.y + area.height).contains(&at.y)
}

/// The line of text at a point, so that the highlighter can follow it.
fn text_line(picture: &Shot, at: MarkPoint) -> Option<MarkArea> {
    let (width, height, scale) = (picture.width as usize, picture.height as usize, picture.scale);
    if at.x < 0.0 || at.y < 0.0 {
        return None;
    }
    let image = Image::new(&picture.pixels, width, height, width * 4).ok()?;
    let line = text_line_at(&image, scale, (at.x * scale) as usize, (at.y * scale) as usize)?;
    let along = |pixels: i32| f64::from(pixels) / scale;
    Some(MarkArea { x: along(line.x), y: along(line.y), width: along(line.width), height: along(line.height) })
}

#[cfg(test)]
mod tests {
    use screenshot_model::MarkTool;

    use super::*;

    struct Ruler;

    impl Measure for Ruler {
        fn measure(&self, text: &str, size: f64) -> (f64, f64) {
            (text.len() as f64 * size / 2.0, size)
        }
    }

    fn session(marks: Option<&str>) -> Session {
        let original = Shot { pixels: vec![255; 200 * 100 * 4], width: 200, height: 100, scale: 2.0, is_shaped: true };
        Session::new(original, marks, Styles::default())
    }

    fn at(x: f64, y: f64) -> MarkPoint {
        MarkPoint { x, y }
    }

    #[test]
    fn a_capture_that_nobody_has_touched_has_nothing_to_keep() {
        let mut session = session(Some("nonsense"));
        assert_eq!((session.marks(), session.take_changes(), session.is_shaped()), (None, false, true));
        assert_eq!(session.pixels(), (200, 100));
    }

    #[test]
    fn turning_and_cropping_can_be_undone() {
        let mut session = session(None);
        session.rotate();
        assert_eq!((session.pixels(), session.version(), session.is_shaped()), ((100, 200), 1, false));
        assert!(session.take_changes());

        session.begin_cropping();
        session.choose_ratio(Ratio::Square);
        assert_eq!(session.pixels(), (100, 200), "nothing happens before somebody wants it");
        session.end_cropping(true);
        assert_eq!(session.pixels(), (100, 100));
        let kept = session.marks().unwrap();

        session.perform(Command::Undo, &Ruler).unwrap();
        session.perform(Command::Undo, &Ruler).unwrap();
        assert_eq!((session.pixels(), session.marks()), ((200, 100), None));

        let again = self::session(Some(&kept));
        assert_eq!((again.pixels(), again.version()), ((100, 100), 1));
    }

    #[test]
    fn covers_places_of_what_is_left() {
        let mut session = session(None);
        session.begin_cropping();
        session.choose_ratio(Ratio::Square);
        session.end_cropping(true);
        let before = session.marks();

        // The finished picture begins 50 pixels further to the right, which are 25 points.
        let place = |x: f64, y: f64| MarkArea { x, y, width: 30.0, height: 8.0 };
        session.take_changes();
        session.cover(&[place(10.0, 20.0), place(10.0, 60.0)]);
        assert!(session.take_changes());
        let kept: serde_json::Value = serde_json::from_str(&session.marks().unwrap()).unwrap();
        let marks = kept["marks"].as_array().unwrap();
        let side = |index: usize, name: &str| marks[index]["area"][name].as_f64().unwrap();
        let area = |index: usize| ["x", "y", "width", "height"].map(|name| side(index, name));
        assert_eq!((marks.len(), area(0), area(1)), (2, [30.0, 10.0, 15.0, 4.0], [30.0, 30.0, 15.0, 4.0]));

        session.perform(Command::Undo, &Ruler).unwrap();
        assert_eq!(session.marks(), before, "one step for all of them");
        session.cover(&[]);
        assert!(session.controller.document.can_redo(), "nothing was found, and nothing has happened");
    }

    #[test]
    fn draws_on_the_picture() {
        let mut session = session(None);
        session.controller.choose(Some(MarkTool::Rectangle));
        assert_eq!(session.pointer(at(20.0, 20.0), 9.0), Pointer::Marks(Cursor::Cross));
        assert_eq!(session.pointer(at(-20.0, 20.0), 9.0), Pointer::Plain);
        session.press(at(10.0, 10.0), 1, 9.0);
        session.drag(at(60.0, 40.0), Keys::default());
        assert!(!session.take_changes(), "the button is still down");
        session.release(&Ruler);
        assert!(session.take_changes() && session.marks().is_some());
    }
}
