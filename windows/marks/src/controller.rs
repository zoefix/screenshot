//! Turns what the pointer does into changes of the marks. All points are those of the document.

use std::fmt;

use screenshot_model::{
    MarkArea, MarkDirection, MarkDocument, MarkHit, MarkModifiers, MarkPart, MarkPoint, MarkSelection, MarkStyle,
    MarkTool,
};

use crate::options::{MarkOption, options};
use crate::styles::Styles;
use crate::tools::is_placed_by_click;

/// How much room a text takes, in points. Only the platform knows its font.
pub trait Measure {
    fn measure(&self, text: &str, size: f64) -> (f64, f64);
}

/// What has to happen now.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Effect {
    /// Marks, selection, tool or style changed.
    pub is_changed: bool,
    /// The user wants to type the text of this mark.
    pub types: Option<u64>,
}

impl Effect {
    pub(crate) fn changed() -> Self {
        Self { is_changed: true, types: None }
    }
}

/// What the pointer looks like.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cursor {
    Cross,
    Text,
    /// Something can be moved.
    Grab,
    Grabbing,
    Resize(MarkDirection),
}

/// What is known about the picture below the pointer.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Hint {
    /// The line of text there, so that the highlighter can follow it.
    pub text_line: Option<MarkArea>,
}

#[derive(Debug, Clone, Copy)]
struct Press {
    start: MarkPoint,
    /// What was under the pointer, which a click means when nothing has been drawn.
    hit: Option<MarkHit>,
    is_creating: bool,
    was_selected: bool,
    follows_text: bool,
    has_moved: bool,
}

pub struct Controller {
    pub document: MarkDocument,
    pub(crate) tool: Option<MarkTool>,
    pub(crate) styles: Styles,
    /// How near a mark or a handle the pointer has to be, in points of the document.
    pub reach: f64,
    /// The mark whose text is being typed.
    typing: Option<u64>,
    press: Option<Press>,
}

impl fmt::Debug for Controller {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Controller").field("tool", &self.tool).finish_non_exhaustive()
    }
}

impl Controller {
    pub fn new(document: MarkDocument, styles: Styles) -> Self {
        Self { document, tool: None, styles, reach: 9.0, typing: None, press: None }
    }

    pub fn is_pressed(&self) -> bool {
        self.press.is_some()
    }

    /// Every mark that has been begun is there, and a tool may be chosen: clicks belong to the marks first.
    pub fn is_in_use(&self) -> bool {
        self.tool.is_some() || !self.document.is_empty()
    }

    pub fn typing(&self) -> Option<u64> {
        self.typing
    }

    // MARK: Tools and styles

    pub fn tool(&self) -> Option<MarkTool> {
        self.tool
    }

    /// Choosing the same tool again puts it away.
    pub fn choose(&mut self, tool: Option<MarkTool>) {
        self.tool = tool.filter(|_| tool != self.tool);
        self.document.select(None);
    }

    pub fn styles(&self) -> &Styles {
        &self.styles
    }

    /// The tool whose options are on offer: that of the selected mark, or the chosen one.
    pub fn styled_tool(&self) -> Option<MarkTool> {
        self.document.selection().map(|selection| selection.tool).or(self.tool)
    }

    pub fn style(&self) -> Option<MarkStyle> {
        self.document.selection().map(|selection| selection.style).or_else(|| Some(self.styles.get(self.tool?)))
    }

    pub fn options(&self) -> Vec<MarkOption> {
        let chosen = self.styled_tool().zip(self.style());
        chosen.map_or_else(Vec::new, |(tool, style)| options(tool, &style))
    }

    /// Changes the style of the selected mark and of everything that this tool is going to draw.
    pub fn restyle(&mut self, change: impl FnOnce(&mut MarkStyle), measure: &impl Measure) -> Effect {
        let Some((tool, mut style)) = self.styled_tool().zip(self.style()) else { return Effect::default() };
        change(&mut style);
        self.styles.set(tool, &style);
        if let Some(MarkSelection { id, .. }) = self.document.selection() {
            self.document.restyle(style);
            // While a text is being typed, only its editor knows what it says. It measures again when it hears of the change.
            if tool == MarkTool::Text && self.typing != Some(id) {
                self.measure(id, measure);
            }
        }
        Effect::changed()
    }

    /// Covers places that somebody else has found, in the way the user covers things.
    pub fn cover(&mut self, places: &[MarkArea]) -> Effect {
        if self.is_pressed() || places.is_empty() {
            return Effect::default();
        }
        self.document.cover(places, &self.styles.get(MarkTool::Redaction));
        Effect::changed()
    }

    // MARK: Pointer

    fn tool_of(&self, id: u64) -> Option<MarkTool> {
        // Only the selected mark tells what it is, so this one has to ask the list of pictures otherwise.
        self.document.selection().filter(|selection| selection.id == id).map(|selection| selection.tool)
    }

    fn is_text(&self, id: u64) -> bool {
        self.document.text(id).is_some()
    }

    /// Returns nothing when the press has nothing to do with marks.
    pub fn press(&mut self, at: MarkPoint, clicks: u32, hint: impl FnOnce() -> Hint) -> Option<Effect> {
        let hit = self.document.hit(at, self.reach);
        let selected = self.document.selection();
        if let Some(hit) = hit.filter(|hit| clicks == 2 && self.is_text(hit.id)) {
            return Some(self.type_into(hit.id));
        }
        if let Some(hit) = hit.filter(|hit| self.is_grabbed(hit, selected.as_ref())) {
            let was_selected = selected.is_some_and(|selected| selected.id == hit.id);
            self.document.select(Some(hit.id));
            self.document.grab(hit.part, at);
            self.press = Some(Press {
                start: at,
                hit: Some(hit),
                is_creating: false,
                was_selected,
                follows_text: false,
                has_moved: false,
            });
            return Some(Effect::changed());
        }
        let Some(tool) = self.tool else {
            selected?;
            self.document.select(None);
            return Some(Effect::changed());
        };
        self.begin(tool, at, hit, hint);
        Some(Effect::changed())
    }

    fn begin(&mut self, tool: MarkTool, at: MarkPoint, hit: Option<MarkHit>, hint: impl FnOnce() -> Hint) {
        let (mut style, mut from, mut follows_text) = (self.styles.get(tool), at, false);
        if tool == MarkTool::Highlighter
            && let Some(line) = hint().text_line
        {
            style.size = line.height + 4.0;
            from.y = line.y + line.height / 2.0;
            follows_text = true;
        }
        self.document.begin(tool, style, from);
        self.press =
            Some(Press { start: at, hit, is_creating: true, was_selected: false, follows_text, has_moved: false });
    }

    pub fn drag(&mut self, to: MarkPoint, is_proportional: bool, is_from_center: bool) -> Effect {
        let Some(press) = &mut self.press else { return Effect::default() };
        press.has_moved |= (to.x - press.start.x).hypot(to.y - press.start.y) >= 2.0;
        if !press.has_moved {
            return Effect::default();
        }
        let proportional = is_proportional || press.follows_text;
        self.document.drag(to, MarkModifiers { proportional, from_center: is_from_center });
        Effect::changed()
    }

    pub fn release(&mut self, measure: &impl Measure) -> Effect {
        let Some(press) = self.press.take() else { return Effect::default() };
        let created = self.document.finish();
        if press.is_creating {
            match created {
                None => self.document.select(press.hit.map(|hit| hit.id)),
                Some(id) if self.tool == Some(MarkTool::Text) => return self.type_into(id),
                Some(_) => {}
            }
        } else if let Some(hit) = press.hit.filter(|hit| self.is_text(hit.id)) {
            if press.has_moved {
                self.measure(hit.id, measure);
            } else if press.was_selected && hit.part == MarkPart::Body {
                return self.type_into(hit.id);
            }
        }
        Effect::changed()
    }

    pub fn cancel_press(&mut self) -> Effect {
        if self.press.take().is_none() {
            return Effect::default();
        }
        self.document.cancel();
        Effect::changed()
    }

    /// Nothing when the pointer has nothing to do with marks.
    pub fn cursor(&self, at: MarkPoint) -> Option<Cursor> {
        let held = self.press.and_then(|press| press.hit);
        if let Some(hit) = held.or_else(|| self.document.hit(at, self.reach)) {
            let selection = self.document.selection();
            if let MarkPart::Handle { index } = hit.part
                && let Some(handle) = selection.iter().flat_map(|all| &all.handles).find(|one| one.index == index)
            {
                return Some(Cursor::Resize(handle.direction));
            }
            let is_creating = self.press.is_some_and(|press| press.is_creating);
            if !is_creating && self.is_grabbed(&hit, selection.as_ref()) {
                return Some(if self.is_pressed() { Cursor::Grabbing } else { Cursor::Grab });
            }
        }
        Some(if self.tool? == MarkTool::Text { Cursor::Text } else { Cursor::Cross })
    }

    /// Handles always; bodies of what is selected; of anything while no tool is chosen; and of its own kind for a tool that
    /// works with clicks, which would otherwise put a second one on top.
    fn is_grabbed(&self, hit: &MarkHit, selected: Option<&MarkSelection>) -> bool {
        if matches!(hit.part, MarkPart::Handle { .. }) || selected.is_some_and(|selected| selected.id == hit.id) {
            return true;
        }
        let Some(tool) = self.tool else { return true };
        is_placed_by_click(tool) && self.kind_of(hit.id) == Some(tool)
    }

    /// The tool that a mark was made with.
    fn kind_of(&self, id: u64) -> Option<MarkTool> {
        if let Some(tool) = self.tool_of(id) {
            return Some(tool);
        }
        // A copy can be asked without changing what is selected here.
        let mut copy = MarkDocument::from_json(&self.document.to_json()).ok()?;
        copy.select(Some(id));
        copy.selection().map(|selection| selection.tool)
    }

    // MARK: Text

    pub(crate) fn type_into(&mut self, id: u64) -> Effect {
        self.press = None;
        self.typing = Some(id);
        self.document.select(Some(id));
        Effect { is_changed: true, types: Some(id) }
    }

    /// Makes room for what has been typed so far.
    pub fn typed(&mut self, text: &str, measure: &impl Measure) {
        if let Some((id, style)) = self.typing.zip(self.style()) {
            let (width, height) = measure.measure(text, style.size);
            self.document.measure(id, width, height);
        }
    }

    /// A text without letters goes away.
    pub fn finish_typing(&mut self, text: &str, measure: &impl Measure) -> Effect {
        let Some(id) = self.typing.take() else { return Effect::default() };
        let text = if text.trim().is_empty() { "" } else { text };
        let size = self.style().map_or(20.0, |style| style.size);
        let (width, height) = measure.measure(text, size);
        self.document.set_text(id, text, width, height);
        Effect::changed()
    }

    /// The size of a text depends on its letters, also after somebody has pulled at a corner.
    pub(crate) fn measure(&mut self, id: u64, measure: &impl Measure) {
        if let Some((text, style)) = self.document.text(id).zip(self.style()) {
            let (width, height) = measure.measure(&text, style.size);
            self.document.measure(id, width, height);
        }
    }
}

#[cfg(test)]
mod tests {
    use screenshot_model::MarkTool::{Arrow, Counter, Highlighter, Rectangle, Text};

    use super::*;
    use crate::keyboard::Command;

    /// Every letter is half as wide as the font is high.
    struct Ruler;

    impl Measure for Ruler {
        fn measure(&self, text: &str, size: f64) -> (f64, f64) {
            (text.chars().count() as f64 * size / 2.0, size * 1.2)
        }
    }

    const ROOM: MarkArea = MarkArea { x: 0.0, y: 0.0, width: 400.0, height: 300.0 };

    fn at(x: f64, y: f64) -> MarkPoint {
        MarkPoint { x, y }
    }

    fn with(tool: MarkTool) -> Controller {
        let mut controller = Controller::new(MarkDocument::new(), Styles::default());
        controller.choose(Some(tool));
        controller
    }

    fn draw(controller: &mut Controller, from: MarkPoint, to: MarkPoint) -> Effect {
        controller.press(from, 1, Hint::default).unwrap();
        controller.drag(to, false, false);
        controller.release(&Ruler)
    }

    #[test]
    fn draws_selects_moves_and_goes_back() {
        let mut controller = with(Rectangle);
        draw(&mut controller, at(10.0, 10.0), at(110.0, 60.0));
        let first = controller.document.selection().expect("what was drawn is selected");
        assert_eq!((first.tool, first.area.width, first.area.height), (Rectangle, 100.0, 50.0));

        // The tool stays, but the line of the selected mark can be grabbed.
        assert_eq!(controller.cursor(at(35.0, 10.0)), Some(Cursor::Grab));
        assert_eq!(controller.cursor(at(60.0, 10.0)), Some(Cursor::Resize(MarkDirection::Top)));
        draw(&mut controller, at(35.0, 10.0), at(55.0, 30.0));
        let moved = controller.document.selection().unwrap();
        assert_eq!((moved.id, moved.area.x, moved.area.y), (first.id, 30.0, 30.0));

        assert!(controller.perform(Command::Undo, ROOM, &Ruler).is_some());
        assert_eq!(controller.document.selection().unwrap().area.x, 10.0);
        assert!(controller.perform(Command::Undo, ROOM, &Ruler).is_some());
        assert!(controller.document.is_empty());
        assert_eq!(controller.perform(Command::Undo, ROOM, &Ruler), None);
        assert!(controller.perform(Command::Redo, ROOM, &Ruler).is_some());
        assert!(!controller.document.is_empty());
    }

    #[test]
    fn a_press_without_a_tool_belongs_to_the_picture() {
        let mut controller = Controller::new(MarkDocument::new(), Styles::default());
        assert_eq!(controller.press(at(5.0, 5.0), 1, Hint::default), None);
        assert_eq!(controller.cursor(at(5.0, 5.0)), None);
        assert!(!controller.is_in_use());
    }

    #[test]
    fn choosing_a_tool_again_puts_it_away() {
        let mut controller = with(Arrow);
        assert_eq!(controller.tool(), Some(Arrow));
        controller.choose(Some(Arrow));
        assert_eq!(controller.tool(), None);
    }

    #[test]
    fn a_text_is_typed_at_once_and_goes_without_letters() {
        let mut controller = with(Text);
        let effect = draw(&mut controller, at(50.0, 50.0), at(50.0, 50.0));
        let id = effect.types.expect("a new text wants letters");
        assert_eq!(controller.typing(), Some(id));
        controller.typed("Hello", &Ruler);
        controller.finish_typing("Hello", &Ruler);
        assert_eq!(controller.document.text(id).as_deref(), Some("Hello"));
        assert_eq!(controller.typing(), None);

        // A click on the selected text opens it again.
        let middle = controller.document.selection().map(|selection| crate::listed::middle(&selection.area)).unwrap();
        controller.press(middle, 1, Hint::default).unwrap();
        assert_eq!(controller.release(&Ruler).types, Some(id));
        controller.finish_typing("  \n", &Ruler);
        assert!(controller.document.is_empty());
    }

    #[test]
    fn a_counter_is_not_put_on_another_one() {
        let mut controller = with(Counter);
        draw(&mut controller, at(50.0, 50.0), at(50.0, 50.0));
        draw(&mut controller, at(150.0, 50.0), at(150.0, 50.0));
        assert_eq!(controller.document.marks().len(), 2);
        draw(&mut controller, at(50.0, 50.0), at(60.0, 80.0));
        assert_eq!(controller.document.marks().len(), 2, "the first one was moved");
    }

    #[test]
    fn a_highlight_follows_the_line_of_text() {
        let mut controller = with(Highlighter);
        let line = MarkArea { x: 0.0, y: 90.0, width: 300.0, height: 20.0 };
        controller.press(at(20.0, 95.0), 1, || Hint { text_line: Some(line) }).unwrap();
        controller.drag(at(200.0, 108.0), false, false);
        controller.release(&Ruler);
        let marks = controller.document.marks();
        let area = marks[0].area;
        assert!(area.y <= 88.0 && area.y + area.height >= 112.0 && area.height < 40.0, "{area:?}");
    }

    #[test]
    fn the_keyboard_can_do_all_of_it() {
        let mut controller = with(Rectangle);
        assert!(controller.perform(Command::Place, ROOM, &Ruler).is_some());
        let first = controller.document.selection().unwrap();
        assert_eq!(crate::listed::middle(&first.area), at(200.0, 150.0));
        controller.perform(Command::Move { dx: 5.0, dy: -3.0 }, ROOM, &Ruler);
        controller.perform(Command::Resize { dx: 10.0, dy: 0.0 }, ROOM, &Ruler);
        let now = controller.document.selection().unwrap().area;
        assert_eq!((now.x, now.y, now.width), (first.area.x + 5.0, first.area.y - 3.0, first.area.width + 10.0));

        assert!(controller.perform(Command::Duplicate, ROOM, &Ruler).is_some());
        let second = controller.document.selection().unwrap().id;
        assert_ne!(second, first.id);
        assert_eq!(controller.perform(Command::Walk { is_forward: true }, ROOM, &Ruler), None, "it is the last one");
        controller.perform(Command::Walk { is_forward: false }, ROOM, &Ruler).unwrap();
        assert_eq!(controller.document.selection().unwrap().id, first.id);
        controller.perform(Command::Delete, ROOM, &Ruler).unwrap();
        assert_eq!(controller.document.marks().len(), 1);

        controller.perform(Command::Walk { is_forward: true }, ROOM, &Ruler).unwrap();
        assert!(controller.perform(Command::Deselect, ROOM, &Ruler).is_some());
        assert_eq!(controller.tool(), Some(Rectangle), "first the mark, then the tool");
        assert!(controller.perform(Command::Deselect, ROOM, &Ruler).is_some());
        assert_eq!(controller.perform(Command::Deselect, ROOM, &Ruler), None);
    }

    #[test]
    fn a_style_is_remembered_and_changes_what_is_selected() {
        let mut controller = with(Arrow);
        draw(&mut controller, at(10.0, 10.0), at(110.0, 60.0));
        controller.restyle(|style| style.color = 0x0A_84FF, &Ruler);
        assert_eq!(controller.document.selection().unwrap().style.color, 0x0A_84FF);
        assert_eq!(controller.styles().get(Arrow).color, 0x0A_84FF);
        assert!(controller.options().iter().any(MarkOption::is_color));
    }
}
