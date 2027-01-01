//! Everything about the marks that needs a mouse otherwise: choosing one, putting one down, moving it and making it larger.

use screenshot_model::{MarkArea, MarkDirection, MarkModifiers, MarkPart, MarkPoint, MarkSelection, MarkTool};

use crate::controller::{Controller, Effect, Measure};
use crate::listed::{list, middle};

const PLAIN: MarkModifiers = MarkModifiers { proportional: false, from_center: false };

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Command {
    Undo,
    Redo,
    Delete,
    Duplicate,
    Deselect,
    /// In points.
    Move {
        dx: f64,
        dy: f64,
    },
    Resize {
        dx: f64,
        dy: f64,
    },
    /// To the next mark, or to the one before. Nothing happens behind the last one.
    Walk {
        is_forward: bool,
    },
    /// Puts down a mark of the chosen tool, or opens the text that is selected.
    Place,
}

impl Controller {
    /// `room` is the part of the document that can be seen: what is put down with the keyboard goes into the middle of it.
    /// Returns nothing when there was nothing to do.
    pub fn perform(&mut self, command: Command, room: MarkArea, measure: &impl Measure) -> Option<Effect> {
        if self.is_pressed() {
            return None;
        }
        let selection = self.document.selection();
        match command {
            Command::Undo => self.document.undo().then(Effect::changed),
            Command::Redo => self.document.redo().then(Effect::changed),
            Command::Delete => {
                self.document.delete(selection?.id);
                Some(Effect::changed())
            }
            Command::Duplicate => self.document.duplicate(selection?.id).map(|_| Effect::changed()),
            Command::Deselect if selection.is_some() => {
                self.document.select(None);
                Some(Effect::changed())
            }
            Command::Deselect => self.tool.take().map(|_| Effect::changed()),
            Command::Move { dx, dy } => {
                selection?;
                self.document.nudge(dx, dy);
                Some(Effect::changed())
            }
            Command::Resize { dx, dy } => self.pull(&selection?, dx, dy, measure),
            Command::Walk { is_forward } => self.walk(is_forward, selection.map(|selection| selection.id)),
            Command::Place => self.place(selection, room),
        }
    }

    fn walk(&mut self, is_forward: bool, from: Option<u64>) -> Option<Effect> {
        let marks = list(&self.document);
        let now = from.and_then(|id| marks.iter().position(|mark| mark.id == id));
        let next = match (now, is_forward) {
            (Some(now), true) => now + 1,
            (Some(now), false) => now.checked_sub(1)?,
            (None, true) => 0,
            (None, false) => marks.len().checked_sub(1)?,
        };
        self.document.select(Some(marks.get(next)?.id));
        Some(Effect::changed())
    }

    /// The keys go on with what has been put down: they move it and make it larger.
    fn place(&mut self, selection: Option<MarkSelection>, room: MarkArea) -> Option<Effect> {
        if let Some(text) = selection.filter(|selection| selection.tool == MarkTool::Text) {
            return Some(self.type_into(text.id));
        }
        let tool = self.tool.filter(|_| room.width > 0.0 && room.height > 0.0)?;
        let reach = (room.width.min(room.height) * 0.16).clamp(12.0, 90.0);
        let way = way(tool, self.free_middle(&room), reach);
        let (&first, rest) = way.split_first()?;
        self.document.begin(tool, self.styles.get(tool), first);
        rest.iter().for_each(|&point| self.document.drag(point, PLAIN));
        let Some(id) = self.document.finish() else { return Some(Effect::changed()) };
        if tool == MarkTool::Text {
            return Some(self.type_into(id));
        }
        // The lines of a pen are not selected by themselves.
        self.document.select(Some(id));
        Some(Effect::changed())
    }

    /// In the middle of what can be seen, but not right on top of another mark.
    fn free_middle(&self, room: &MarkArea) -> MarkPoint {
        const STEP: f64 = 16.0;
        let marks = list(&self.document);
        let is_taken =
            |at: MarkPoint| marks.iter().any(|mark| (mark.middle.x - at.x).hypot(mark.middle.y - at.y) < STEP / 2.0);
        let mut place = middle(room);
        for _ in 0..20 {
            if !is_taken(place) {
                break;
            }
            place.x = (place.x + STEP).min(room.x + room.width);
            place.y = (place.y + STEP).min(room.y + room.height);
        }
        place
    }

    /// Takes hold of what makes a mark larger to the right and downwards: the tip of an arrow, the edge of a magnifier, or
    /// the lower right corner. The lines of a pen have nothing like that.
    fn pull(&mut self, selection: &MarkSelection, dx: f64, dy: f64, measure: &impl Measure) -> Option<Effect> {
        let handles = &selection.handles;
        let tip = if selection.tool == MarkTool::Arrow {
            handles.iter().find(|handle| handle.index == 1)
        } else {
            handles.iter().find(|handle| handle.direction == MarkDirection::BottomRight)
        };
        let handle = tip.or(handles.first())?;
        let start = handle.position;
        let by = if selection.tool == MarkTool::Magnifier { (dx + dy, 0.0) } else { (dx, dy) };
        self.document.grab(MarkPart::Handle { index: handle.index }, start);
        self.document.drag(MarkPoint { x: start.x + by.0, y: start.y + by.1 }, PLAIN);
        self.document.finish();
        if selection.tool == MarkTool::Text {
            self.measure(selection.id, measure);
        }
        Some(Effect::changed())
    }
}

/// Where the pointer would go for a mark of a usual size.
fn way(tool: MarkTool, middle: MarkPoint, reach: f64) -> Vec<MarkPoint> {
    let point = |dx: f64, dy: f64| MarkPoint { x: middle.x + dx * reach, y: middle.y + dy * reach };
    match tool {
        MarkTool::Arrow => vec![point(-1.0, 1.0), point(1.0, -1.0)],
        MarkTool::Rectangle | MarkTool::Ellipse | MarkTool::Redaction | MarkTool::Spotlight => {
            vec![point(-1.5, -1.0), point(1.5, 1.0)]
        }
        MarkTool::Pen | MarkTool::Highlighter => vec![point(-1.5, 0.0), point(1.5, 0.0)],
        MarkTool::Magnifier => vec![middle, point(1.0, 0.0)],
        MarkTool::Text | MarkTool::Counter | MarkTool::Stamp => vec![middle],
    }
}
