//! Marks on the selection: what the pointer and the keyboard do to them, and the letters of a text.

use screenshot_access::is_wanted;
use screenshot_marks::{Command, Controller, Cursor, Effect, Hint, Step, Styles, Typing};
use screenshot_model::{MarkArea, MarkDocument, MarkTool};
use screenshot_settings::key;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    VIRTUAL_KEY, VK_BACK, VK_CONTROL, VK_DELETE, VK_DOWN, VK_END, VK_ESCAPE, VK_HOME, VK_LEFT, VK_MENU, VK_RETURN,
    VK_RIGHT, VK_SHIFT, VK_SPACE, VK_TAB, VK_UP,
};
use windows::core::Result;

use super::App;
use super::selecting::is_down;
use super::visit::Rest;
use crate::access::marks;
use crate::geometry::{Area, Point};
use crate::output::copy_text;
use crate::overlay::{Marks, Pick, Said, Stop, is_allowed, name_of, place_candidates, said, tool_name};
use crate::pasting::text_on_clipboard;
use crate::report::now;
use crate::texts;

/// What was drawn during one selection. There is nothing of it as long as nobody has chosen a tool.
#[derive(Debug)]
pub struct Drawing {
    pub controller: Controller,
    pub typing: Option<Typing>,
    /// The monitor that was drawn on.
    pub index: usize,
    /// The pointer went down on a mark.
    is_pressed: bool,
    /// The pointer selects letters.
    is_selecting: bool,
    /// Escape has said that it would throw the marks away.
    has_warned: bool,
    /// The first half of a letter that takes two units.
    half: Option<u16>,
    /// The places that somebody is looking for belong to this round.
    search: u32,
}

/// For commands that put nothing down.
pub(super) const NO_ROOM: MarkArea = MarkArea { x: 0.0, y: 0.0, width: 0.0, height: 0.0 };

/// The marks of a monitor, and the layer that shows them.
pub(super) fn both(app: &mut App) -> Option<(&mut Drawing, &Marks)> {
    let drawing = app.visit.as_mut()?.drawing.as_mut()?;
    let marks = app.slots.get(drawing.index)?.curtain.marks()?;
    Some((drawing, marks))
}

impl App {
    /// Whether clicks belong to the marks first.
    pub(super) fn is_marking(&self) -> bool {
        self.visit.as_ref().and_then(|visit| visit.drawing.as_ref()).is_some_and(|it| it.controller.is_in_use())
    }

    pub(super) fn is_typing(&self) -> bool {
        self.visit.as_ref().and_then(|visit| visit.drawing.as_ref()).is_some_and(|it| it.typing.is_some())
    }

    /// The marks, if there are any, for a picture of an area of this monitor.
    pub(super) fn drawn_marks(&self, area: Area) -> Option<MarkDocument> {
        let drawing = self.visit.as_ref()?.drawing.as_ref()?;
        if drawing.controller.document.is_empty() {
            return None;
        }
        let marks = self.slots.get(drawing.index)?.curtain.marks()?;
        let MarkArea { x, y, width, height } = marks.area(area);
        Some(drawing.controller.document.placed(-x, -y, width, height))
    }

    // MARK: Tools

    pub(super) fn choose_tool(&mut self, tool: MarkTool) -> Result<()> {
        let Some(visit) = &self.visit else { return Ok(()) };
        let index = visit.active;
        if !self.slots[index].selection.is_chosen() {
            return Ok(());
        }
        self.end_typing()?;
        self.slots[index].curtain.prepare_marks(&self.easel)?;
        let Some(visit) = &mut self.visit else { return Ok(()) };
        visit.is_picking = false;
        // The area may be on another monitor by now. As long as there are marks, it cannot go anywhere else.
        if visit.drawing.as_ref().is_some_and(|drawing| drawing.index != index) {
            visit.drawing = None;
        }
        let styles = || Styles::from_text(&self.settings.get(&key::MARK_STYLES));
        let drawing = visit.drawing.get_or_insert_with(|| Drawing {
            controller: Controller::new(MarkDocument::new(), styles()),
            typing: None,
            index,
            is_pressed: false,
            is_selecting: false,
            has_warned: false,
            half: None,
            search: 0,
        });
        drawing.controller.choose(Some(tool));
        let is_chosen = drawing.controller.tool().is_some();
        self.report.say("tool", &[now()]);
        // With the keyboard on its button everybody hears that from the button.
        if !matches!(self.slots[index].curtain.stop(), Some(Stop::Button(_))) {
            self.announce(if is_chosen { tool_name(tool) } else { texts::ACCESS_TOOL_NONE }.get(), false);
        }
        self.refresh(index, None)
    }

    /// Somebody has clicked on one of the options.
    pub(super) fn pick(&mut self, pick: Pick) -> Result<()> {
        match pick {
            Pick::Choice(choice) => {
                let Some((drawing, marks)) = both(self) else { return Ok(()) };
                let effect = drawing.controller.restyle(|style| choice.apply(style), marks);
                // A text that is being typed needs another place for its letters.
                if let Some(typing) = &drawing.typing {
                    drawing.controller.typed(&typing.shown(), marks);
                }
                self.keep_styles();
                self.act(effect)
            }
            Pick::Secrets => self.find_secrets(),
        }
    }

    fn keep_styles(&mut self) {
        if let Some(drawing) = self.visit.as_ref().and_then(|visit| visit.drawing.as_ref()) {
            let text = drawing.controller.styles().to_text();
            self.settings.set(&key::MARK_STYLES, text);
        }
    }

    /// From now on a click takes a color, or not any more.
    pub(super) fn toggle_picking(&mut self) -> Result<()> {
        let Some(visit) = &mut self.visit else { return Ok(()) };
        let has_color = visit.drawing.as_ref().is_some_and(|drawing| drawing.controller.style().is_some());
        visit.is_picking = has_color && !visit.is_picking;
        let (index, is_picking) = (visit.active, visit.is_picking);
        if is_picking {
            self.announce(texts::MARKS_PICK_COLOR.get(), false);
        }
        let at = self.pointer_on(index);
        self.refresh(index, Some(at))
    }

    pub(super) fn pick_color(&mut self, index: usize, at: Point) -> Result<()> {
        let color = self.slots[index].curtain.color(&self.easel, at);
        if let Some(visit) = &mut self.visit {
            visit.is_picking = false;
        }
        let Some(([red, green, blue], (drawing, marks))) = color.zip(both(self)) else {
            return self.refresh(index, None);
        };
        let color = u32::from_be_bytes([0, red, green, blue]);
        let effect = drawing.controller.restyle(|style| style.color = color, marks);
        self.keep_styles();
        self.act(effect)
    }

    /// Covers whatever looks like an address, a number or a key. It may miss some, so the user is asked to look again.
    fn find_secrets(&mut self) -> Result<()> {
        let Some(visit) = &self.visit else { return Ok(()) };
        let (id, index) = (visit.id, visit.active);
        let Some(area) = self.slots[index].selection.area() else { return Ok(()) };
        let Some(shot) = self.shot(index, area) else { return Ok(()) };
        let Some(drawing) = self.visit.as_mut().and_then(|visit| visit.drawing.as_mut()) else { return Ok(()) };
        drawing.search += 1;
        let search = drawing.search;
        self.remark(index, texts::SECRETS_BUSY.get(), "")?;
        self.desk.ask(shot, move |app, reading| {
            let is_wanted = app.visit.as_ref().filter(|visit| visit.id == id).and_then(|visit| visit.drawing.as_ref());
            if is_wanted.is_none_or(|drawing| drawing.search != search) {
                return Ok(());
            }
            let words = match reading {
                Ok(reading) => {
                    let Some((drawing, marks)) = both(app) else { return Ok(()) };
                    let found = marks.area(area);
                    let scale = area.width() as f64 / found.width.max(0.001);
                    let places: Vec<MarkArea> = reading
                        .secrets()
                        .iter()
                        .flat_map(|secret| &secret.areas)
                        .map(|place| MarkArea {
                            x: found.x + f64::from(place.x) / scale,
                            y: found.y + f64::from(place.y) / scale,
                            width: f64::from(place.width) / scale,
                            height: f64::from(place.height) / scale,
                        })
                        .collect();
                    drawing.controller.cover(&places);
                    app.refresh(index, None)?;
                    match places.len() {
                        0 => texts::SECRETS_NONE.get().to_owned(),
                        count => texts::SECRETS_DONE.with(&count.to_string()),
                    }
                }
                Err(_) => texts::READ_FAILED.get().to_owned(),
            };
            app.remark(index, &words, "")
        });
        Ok(())
    }

    // MARK: Pointer

    /// Returns false when the press has nothing to do with marks.
    pub(super) fn press_mark(&mut self, index: usize, at: Point, clicks: u32) -> Result<bool> {
        let is_shift = is_down(VK_SHIFT);
        let Some((drawing, marks)) = both(self).filter(|(drawing, _)| drawing.index == index) else {
            return Ok(false);
        };
        if let Some(typing) = &mut drawing.typing {
            let Some(letter) = marks.letter_at(&drawing.controller, at, false).filter(|_| !typing.is_composing())
            else {
                self.end_typing()?;
                return Ok(true);
            };
            if clicks == 2 {
                typing.select_word(letter);
            } else {
                typing.put(letter, is_shift);
                drawing.is_selecting = true;
            }
            self.refresh(index, None)?;
            return Ok(true);
        }
        let line = || Hint { text_line: marks.text_line(at) };
        let Some(effect) = drawing.controller.press(marks.point(at), clicks, line) else { return Ok(false) };
        drawing.is_pressed = drawing.controller.is_pressed();
        self.act(effect)?;
        Ok(true)
    }

    /// The same for everything that the pointer does until it goes up again.
    pub(super) fn drag_mark(&mut self, at: Point) -> Result<bool> {
        let (is_proportional, is_from_center) = (is_down(VK_SHIFT), is_down(VK_MENU));
        let Some((drawing, marks)) = both(self) else { return Ok(false) };
        let index = drawing.index;
        if drawing.is_selecting {
            if let (Some(letter), Some(typing)) = (marks.letter_at(&drawing.controller, at, true), &mut drawing.typing)
            {
                typing.put(letter, true);
            }
            self.refresh(index, None)?;
            return Ok(true);
        }
        if !drawing.is_pressed {
            return Ok(false);
        }
        let start = now();
        let effect = drawing.controller.drag(marks.point(at), is_proportional, is_from_center);
        self.act(effect)?;
        self.report.say("painted", &[start, now()]);
        Ok(true)
    }

    pub(super) fn release_mark(&mut self, at: Point) -> Result<bool> {
        if !self.drag_mark(at)? {
            return Ok(false);
        }
        let Some((drawing, marks)) = both(self) else { return Ok(false) };
        if std::mem::take(&mut drawing.is_selecting) {
            return Ok(true);
        }
        drawing.is_pressed = false;
        let effect = drawing.controller.release(marks);
        self.report.say("drawn", &[now()]);
        self.act(effect)?;
        Ok(true)
    }

    /// What the pointer looks like above the marks, or nothing when it has nothing to do with them.
    pub(super) fn mark_cursor(&self, index: usize, at: Point) -> Option<Cursor> {
        let drawing = self.visit.as_ref()?.drawing.as_ref().filter(|drawing| drawing.index == index)?;
        let marks = self.slots[index].curtain.marks()?;
        if drawing.typing.is_some() {
            return marks.letter_at(&drawing.controller, at, false).map(|_| Cursor::Text);
        }
        drawing.controller.cursor(marks.point(at))
    }

    // MARK: Keyboard

    /// Does what a key means while marks are drawn. Returns false when it means something else.
    pub(super) fn mark_key(&mut self, key: VIRTUAL_KEY, is_repeat: bool) -> Result<bool> {
        let (is_control, is_shift) = (is_down(VK_CONTROL), is_down(VK_SHIFT));
        let Some(index) = self.visit.as_ref().and_then(|visit| visit.drawing.as_ref()).map(|drawing| drawing.index)
        else {
            return Ok(false);
        };
        let Some(area) = self.slots[index].selection.area() else { return Ok(false) };
        let scale = f64::from(self.slots[index].curtain.monitor.scale);
        let step = if is_shift { 10.0 } else { 1.0 } / scale;
        let go = |dx: f64, dy: f64| {
            let (dx, dy) = (dx * step, dy * step);
            if is_control { Command::Resize { dx, dy } } else { Command::Move { dx, dy } }
        };
        let command = match key {
            VK_LEFT => go(-1.0, 0.0),
            VK_RIGHT => go(1.0, 0.0),
            VK_UP => go(0.0, -1.0),
            VK_DOWN => go(0.0, 1.0),
            VK_DELETE | VK_BACK => Command::Delete,
            VK_SPACE if !is_repeat => Command::Place,
            VIRTUAL_KEY(0x5A) if is_control => {
                if is_shift {
                    Command::Redo
                } else {
                    Command::Undo
                }
            }
            VIRTUAL_KEY(0x59) if is_control => Command::Redo,
            VIRTUAL_KEY(0x44) if is_control => Command::Duplicate,
            _ => return Ok(false),
        };
        let Some((drawing, marks)) = both(self) else { return Ok(false) };
        let words = words_about(command, drawing);
        let Some(effect) = drawing.controller.perform(command, marks.area(area), marks) else { return Ok(false) };
        self.announce(&words, false);
        if matches!(command, Command::Move { .. } | Command::Resize { .. }) {
            self.tell_later(Rest::Mark);
        }
        self.act(effect)?;
        Ok(true)
    }

    pub(super) fn undo(&mut self) -> Result<()> {
        self.end_typing()?;
        let Some((drawing, marks)) = both(self) else { return Ok(()) };
        let Some(effect) = drawing.controller.perform(Command::Undo, NO_ROOM, marks) else { return Ok(()) };
        self.announce(texts::ACTION_UNDO.get(), false);
        self.act(effect)
    }

    /// One step back. Returns false when nothing is chosen any more and nothing would be lost.
    pub(super) fn step_back_from_marks(&mut self) -> Result<bool> {
        let Some((drawing, marks)) = both(self) else { return Ok(false) };
        let index = drawing.index;
        if let Some(effect) = drawing.controller.perform(Command::Deselect, NO_ROOM, marks) {
            self.act(effect)?;
            return Ok(true);
        }
        if drawing.controller.document.is_empty() || drawing.has_warned {
            return Ok(false);
        }
        drawing.has_warned = true;
        self.remark(index, texts::SELECTION_DISCARD.get(), "Esc")?;
        Ok(true)
    }

    // MARK: Typing

    /// Takes a key that is no letter. Everything else waits until the text is done.
    pub(super) fn type_into_mark(&mut self, key: VIRTUAL_KEY) -> Result<()> {
        let (is_control, is_shift) = (is_down(VK_CONTROL), is_down(VK_SHIFT));
        let window = self.window;
        let Some((drawing, marks)) = both(self) else { return Ok(()) };
        let index = drawing.index;
        let (Some(typing), Some(letters)) = (&mut drawing.typing, marks.letters()) else { return Ok(()) };
        // These keys belong to the input method, which says itself what has become of them.
        if typing.is_composing() {
            return Ok(());
        }
        let stops = letters.stops();
        let step = if is_control { Step::Word } else { Step::Character };
        match key {
            VK_ESCAPE => return self.end_typing(),
            VK_RETURN if is_control => return self.end_typing(),
            VK_RETURN => {
                typing.insert("\n");
            }
            VK_TAB => return self.end_typing(),
            VK_BACK => typing.delete(false, step, stops),
            VK_DELETE => typing.delete(true, step, stops),
            VK_LEFT => typing.walk(false, step, is_shift, stops),
            VK_RIGHT => typing.walk(true, step, is_shift, stops),
            VK_UP | VK_DOWN => typing.put(letters.line_away(typing.caret(), key == VK_DOWN), is_shift),
            VK_HOME | VK_END if is_control => typing.walk(key == VK_END, Step::All, is_shift, stops),
            VK_HOME | VK_END => typing.put(letters.line_end(typing.caret(), key == VK_END), is_shift),
            VIRTUAL_KEY(0x41) if is_control => typing.select_all(),
            VIRTUAL_KEY(0x43 | 0x58) if is_control && !typing.selected().is_empty() => {
                let is_copied = copy_text(window, typing.copied());
                if key == VIRTUAL_KEY(0x58) && is_copied {
                    typing.insert("");
                }
            }
            VIRTUAL_KEY(0x56) if is_control => {
                if let Some(text) = text_on_clipboard(window) {
                    typing.insert(&text);
                }
            }
            _ => return Ok(()),
        }
        self.typed(index)
    }

    /// Takes one unit of a letter that the keyboard has made.
    pub(super) fn type_letter(&mut self, unit: u16) -> Result<()> {
        let Some((drawing, _)) = both(self) else { return Ok(()) };
        let (index, half) = (drawing.index, drawing.half.take());
        let letters = match half {
            Some(first) => char::decode_utf16([first, unit]).next().and_then(std::result::Result::ok),
            None if (0xD800..0xDC00).contains(&unit) => {
                drawing.half = Some(unit);
                None
            }
            None => char::from_u32(unit.into()).filter(|letter| !letter.is_control()),
        };
        let (Some(letter), Some(typing)) = (letters, &mut drawing.typing) else { return Ok(()) };
        typing.insert(letter.encode_utf8(&mut [0; 4]));
        self.typed(index)
    }

    pub(super) fn hear_input_method(&mut self) -> Result<()> {
        while let Some(words) = said() {
            let Some((drawing, _)) = both(self) else { return Ok(()) };
            let (index, Some(typing)) = (drawing.index, &mut drawing.typing) else { return Ok(()) };
            match words {
                Said::Letters(letters) => {
                    typing.insert(&letters);
                }
                Said::Draft { letters, caret } => typing.compose(&letters, caret),
            }
            self.typed(index)?;
        }
        Ok(())
    }

    /// The text has other letters now, so it takes other room.
    fn typed(&mut self, index: usize) -> Result<()> {
        if let Some((drawing, marks)) = both(self)
            && let Some(typing) = &drawing.typing
        {
            drawing.controller.typed(&typing.shown(), marks);
        }
        self.refresh(index, None)?;
        let curtain = &self.slots[index].curtain;
        if let Some(marks) = curtain.marks() {
            place_candidates(curtain.window, marks.caret());
        }
        Ok(())
    }

    /// What has been typed so far gets into the document.
    pub(super) fn end_typing(&mut self) -> Result<()> {
        let Some((drawing, marks)) = both(self) else { return Ok(()) };
        let Some(typing) = drawing.typing.take() else { return Ok(()) };
        (drawing.half, drawing.is_selecting) = (None, false);
        let (index, effect) = (drawing.index, drawing.controller.finish_typing(typing.text(), marks));
        is_allowed(self.slots[index].curtain.window, false);
        self.act(effect)
    }

    /// Does what has to follow a change of the marks.
    pub(super) fn act(&mut self, effect: Effect) -> Result<()> {
        let Some((drawing, marks)) = both(self) else { return Ok(()) };
        let index = drawing.index;
        if let Some(id) = effect.types {
            let typing = Typing::new(&drawing.controller.document.text(id).unwrap_or_default());
            drawing.controller.typed(&typing.shown(), marks);
            drawing.typing = Some(typing);
            is_allowed(self.slots[index].curtain.window, true);
            self.typed(index)?;
            self.report.say("typing", &[now()]);
        }
        if effect.is_changed {
            if let Some(visit) = &mut self.visit {
                visit.is_picking = false;
                if let Some(drawing) = &mut visit.drawing {
                    drawing.has_warned = false;
                }
            }
            self.slots[index].curtain.say(&self.easel, None)?;
            self.refresh(index, None)?;
        }
        Ok(())
    }
}

/// What there is to hear about a command, as long as it is not about an annotation that gets the keyboard: the one that
/// is there then is read anyway. Listing them takes a while, so this is only for those who listen.
fn words_about(command: Command, drawing: &Drawing) -> String {
    let document = &drawing.controller.document;
    match command {
        Command::Undo => texts::ACTION_UNDO.get().to_owned(),
        Command::Redo => texts::STUDIO_MENU_REDO.get().to_owned(),
        Command::Delete if is_wanted() => {
            let id = document.selection().map(|selection| selection.id);
            let mark = marks::list(document).into_iter().find(|mark| Some(mark.id) == id);
            mark.map_or_else(String::new, |mark| texts::ACCESS_MARK_DELETED.with(&name_of(&mark)))
        }
        _ => String::new(),
    }
}
