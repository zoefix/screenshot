//! What is on the board, and what the pointer and the keys do to it. Knows nothing about windows.

use screenshot_marks::{Command, Controller, Hint, Measure};
use screenshot_model::{MarkArea, MarkDocument, MarkPoint, MarkTool};

use super::farewells::Farewells;
use super::tools::{self, Choice, choice};
use crate::recording::bar::Palette;

/// There are no texts here whose room somebody would have to know.
struct NoTexts;

impl Measure for NoTexts {
    fn measure(&self, _: &str, _: f64) -> (f64, f64) {
        (0.0, 0.0)
    }
}

/// What a key stands for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Key {
    /// Does with a mark what the mouse does otherwise. Deletes all of them if none is chosen.
    Arrange(Command),
    TakeBack,
    /// Escape, one step back.
    Back,
    Letter(char),
}

/// What somebody else has to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wish {
    /// Drawing is over. The marks stay.
    Stop,
    /// Marks should go away by themselves, or not any more.
    Fade,
}

#[derive(Debug)]
pub struct Sketch {
    controller: Controller,
    farewells: Farewells,
    /// Something has gone by itself. From then on only the last mark that is still there can be taken back.
    has_faded: bool,
    /// The keyboard has put a mark down or gone to one, and is not done with it.
    is_arranging: bool,
}

impl Sketch {
    pub fn new() -> Self {
        let mut controller = Controller::new(MarkDocument::new(), tools::styles());
        controller.choose(Some(tools::TOOLS[0]));
        Self { controller, farewells: Farewells::default(), has_faded: false, is_arranging: false }
    }

    pub fn document(&self) -> &MarkDocument {
        &self.controller.document
    }

    fn tool(&self) -> MarkTool {
        self.controller.tool().unwrap_or(tools::TOOLS[0])
    }

    /// The mark that the keyboard is not done with.
    pub fn held(&self) -> Option<u64> {
        self.controller.document.selection().filter(|_| self.is_arranging).map(|selection| selection.id)
    }

    /// What the tools show about all this.
    pub fn palette(&self, is_fading: bool) -> Palette {
        let has_marks = !self.document().is_empty();
        Palette {
            tool: self.controller.tool(),
            color: self.controller.styles().get(self.tool()).color,
            can_take_back: if self.has_faded { has_marks } else { self.document().can_undo() },
            has_marks,
            is_fading,
        }
    }

    // MARK: Pointer

    pub fn press(&mut self, at: MarkPoint) {
        self.rest();
        self.controller.press(at, 1, Hint::default);
    }

    /// Returns whether anything has changed.
    pub fn drag(&mut self, to: MarkPoint, is_proportional: bool, is_from_center: bool) -> bool {
        self.controller.drag(to, is_proportional, is_from_center).is_changed
    }

    /// The next stroke has nothing to do with this one.
    pub fn release(&mut self) {
        self.controller.release(&NoTexts);
        self.rest();
    }

    /// Nobody does anything with the marks any more.
    pub fn stop(&mut self) {
        self.controller.cancel_press();
        self.rest();
    }

    fn rest(&mut self) {
        self.is_arranging = false;
        self.controller.document.select(None);
    }

    // MARK: Tools

    pub fn choose(&mut self, choice: Choice) {
        match choice {
            // The controller would put the same tool away.
            Choice::Tool(tool) if self.controller.tool() != Some(tool) => {
                self.is_arranging = false;
                self.controller.choose(Some(tool));
            }
            Choice::Tool(_) => {}
            Choice::Color(color) => self.paint(color),
        }
    }

    fn paint(&mut self, color: u32) {
        let (held, tool) = (self.held(), self.tool());
        if held.is_some() {
            self.controller.restyle(|style| style.color = color, &NoTexts);
        }
        let mut styles = self.controller.styles().clone();
        tools::paint(&mut styles, tool, color);
        let document = std::mem::take(&mut self.controller.document);
        self.controller = Controller::new(document, styles);
        self.controller.choose(Some(tool));
        self.controller.document.select(held);
    }

    // Any change would end a stroke that somebody is still drawing.

    pub fn take_back(&mut self) {
        if self.controller.is_pressed() {
            return;
        }
        self.is_arranging = false;
        if !self.has_faded {
            self.controller.document.undo();
        } else if let Some(last) = self.document().marks().iter().map(|mark| mark.id).max() {
            self.controller.document.delete(last);
        }
        self.controller.document.select(None);
    }

    pub fn clear(&mut self) {
        if !self.controller.is_pressed() {
            self.is_arranging = false;
            self.controller.document.clear();
        }
    }

    // MARK: Keyboard

    /// `room` is where a mark goes that the keyboard puts down.
    pub fn press_key(&mut self, key: Key, room: MarkArea) -> Option<Wish> {
        match key {
            Key::Arrange(command) => self.arrange(command, room),
            Key::TakeBack => self.take_back(),
            Key::Back if self.held().is_some() => self.rest(),
            Key::Back | Key::Letter('d') => return Some(Wish::Stop),
            Key::Letter('f') => return Some(Wish::Fade),
            Key::Letter(letter) => {
                if let Some(choice) = choice(letter) {
                    self.choose(choice);
                }
            }
        }
        None
    }

    fn arrange(&mut self, command: Command, room: MarkArea) {
        let has_done_something = self.controller.perform(command, room, &NoTexts).is_some();
        match command {
            Command::Delete if !has_done_something => self.clear(),
            // Behind the last one it begins again.
            Command::Walk { .. } if !has_done_something => self.rest(),
            _ if has_done_something => self.is_arranging = self.document().selection().is_some(),
            _ => {}
        }
    }

    /// From now on the keys are for this mark.
    pub fn hold(&mut self, id: u64) {
        if !self.controller.is_pressed() {
            self.controller.document.select(Some(id));
            self.is_arranging = self.document().selection().is_some();
        }
    }

    // MARK: Time

    /// Every mark gets its own time to go, or none of them has one. `now` is in seconds.
    pub fn plan(&mut self, is_fading: bool, now: f64) {
        if self.controller.is_pressed() {
            return;
        }
        if is_fading {
            let marks: Vec<u64> = self.document().marks().iter().map(|mark| mark.id).collect();
            self.farewells.plan(&marks, now);
        } else {
            self.farewells.forget();
        }
    }

    /// Returns whether a mark has gone.
    pub fn tick(&mut self, now: f64) -> bool {
        if self.controller.is_pressed() {
            return false;
        }
        let due = self.farewells.take_due(now, self.held());
        due.iter().for_each(|&id| self.controller.document.delete(id));
        self.has_faded |= !due.is_empty();
        !due.is_empty()
    }

    /// Whether anybody has to look at the clock.
    pub fn is_waiting(&self) -> bool {
        !self.farewells.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOM: MarkArea = MarkArea { x: 0.0, y: 0.0, width: 400.0, height: 300.0 };

    fn at(x: f64, y: f64) -> MarkPoint {
        MarkPoint { x, y }
    }

    fn draw(sketch: &mut Sketch, from: MarkPoint, to: MarkPoint) {
        sketch.press(from);
        assert!(sketch.drag(to, false, false));
        sketch.release();
    }

    fn count(sketch: &Sketch) -> usize {
        sketch.document().marks().len()
    }

    #[test]
    fn a_stroke_never_moves_the_one_before() {
        let mut sketch = Sketch::new();
        sketch.choose(Choice::Tool(MarkTool::Rectangle));
        draw(&mut sketch, at(10.0, 10.0), at(110.0, 60.0));
        // That would be a handle if the mark was still selected.
        draw(&mut sketch, at(10.0, 10.0), at(60.0, 110.0));
        assert_eq!(count(&sketch), 2);
        assert!(sketch.document().selection().is_none(), "its handles would be in the movie");
        sketch.take_back();
        assert_eq!(count(&sketch), 1);
        assert!(sketch.palette(false).can_take_back);
        sketch.clear();
        assert!(!sketch.palette(false).has_marks);
    }

    #[test]
    fn a_color_stays_with_its_tools() {
        let mut sketch = Sketch::new();
        sketch.choose(Choice::Color(0x0A_84FF));
        draw(&mut sketch, at(10.0, 10.0), at(110.0, 60.0));
        sketch.choose(Choice::Tool(MarkTool::Arrow));
        sketch.choose(Choice::Tool(MarkTool::Arrow));
        let palette = sketch.palette(true);
        assert_eq!((palette.tool, palette.color, palette.is_fading), (Some(MarkTool::Arrow), 0x0A_84FF, true));
        assert_eq!(count(&sketch), 1, "what was drawn stays");
        assert!(palette.can_take_back);
        sketch.choose(Choice::Tool(MarkTool::Highlighter));
        assert_ne!(sketch.palette(false).color, 0x0A_84FF);
    }

    #[test]
    fn the_keyboard_can_draw_as_well() {
        let mut sketch = Sketch::new();
        let press = |sketch: &mut Sketch, key: Key| sketch.press_key(key, ROOM);
        assert_eq!(press(&mut sketch, Key::Letter('4')), None);
        assert_eq!(press(&mut sketch, Key::Arrange(Command::Place)), None);
        assert!(sketch.held().is_some());
        press(&mut sketch, Key::Letter('7'));
        let held = sketch.document().selection().unwrap();
        assert_eq!((held.tool, held.style.color), (MarkTool::Rectangle, 0x30_D158), "the mark gets the new color");
        press(&mut sketch, Key::Arrange(Command::Move { dx: 5.0, dy: 0.0 }));
        assert_eq!(sketch.document().selection().unwrap().area.x, held.area.x + 5.0);
        assert_eq!(press(&mut sketch, Key::Back), None, "first the mark");
        assert!(sketch.held().is_none());
        assert_eq!(press(&mut sketch, Key::Back), Some(Wish::Stop));
        assert_eq!(press(&mut sketch, Key::Letter('d')), Some(Wish::Stop));
        assert_eq!(press(&mut sketch, Key::Letter('f')), Some(Wish::Fade));
        assert_eq!(press(&mut sketch, Key::Letter('x')), None);
    }

    #[test]
    fn delete_means_the_chosen_mark_or_all_of_them() {
        let mut sketch = Sketch::new();
        for y in [20.0, 60.0, 100.0] {
            draw(&mut sketch, at(10.0, y), at(110.0, y));
        }
        sketch.press_key(Key::Arrange(Command::Walk { is_forward: true }), ROOM);
        sketch.press_key(Key::Arrange(Command::Delete), ROOM);
        assert_eq!(count(&sketch), 2);
        sketch.press_key(Key::Back, ROOM);
        sketch.press_key(Key::Arrange(Command::Delete), ROOM);
        assert_eq!(count(&sketch), 0);
    }

    #[test]
    fn marks_go_by_themselves_unless_somebody_holds_them() {
        let mut sketch = Sketch::new();
        draw(&mut sketch, at(10.0, 10.0), at(110.0, 60.0));
        sketch.plan(true, 0.0);
        draw(&mut sketch, at(10.0, 90.0), at(110.0, 90.0));
        sketch.plan(true, 2.0);
        assert!(!sketch.tick(2.9) && sketch.is_waiting());
        assert!(sketch.tick(3.0));
        assert_eq!(count(&sketch), 1);
        sketch.press(at(200.0, 200.0));
        assert!(!sketch.tick(9.0), "not in the middle of a stroke");
        sketch.stop();
        // Undoing would bring back what has gone.
        sketch.take_back();
        assert!(count(&sketch) == 0 && !sketch.palette(true).can_take_back);
        sketch.plan(false, 9.0);
        assert!(!sketch.is_waiting());
    }
}
