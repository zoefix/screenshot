//! Drawing, moving and pulling: everything between pressing the pointer and releasing it.

use kurbo::{Point, Vec2};

use super::MarkDocument;
use crate::drawing::Drawing;
use crate::geometry::MarkPoint;
use crate::mark::{Mark, seed};
use crate::selection::{MarkHandle, MarkModifiers, MarkPart};
use crate::style::{MAX_NUMBER, MarkStyle, MarkTool};

#[derive(Debug)]
pub(super) enum Gesture {
    /// Makes a new mark.
    Draw {
        id: u64,
        drawing: Drawing,
        /// What was selected before.
        selected: Option<u64>,
    },
    /// Moves a mark or pulls one of its handles.
    Change {
        id: u64,
        before: Mark,
        /// Where the pointer took hold of it.
        from: Point,
        handle: Option<MarkHandle>,
    },
}

impl MarkDocument {
    /// Starts a new mark. It appears as soon as it is large enough to be meant.
    pub fn begin(&mut self, tool: MarkTool, style: MarkStyle, at: MarkPoint) {
        self.finish();
        self.content.tidy();
        let Some(from) = at.checked().filter(|_| !self.content.is_full()) else { return };
        let mut style = style.fitted(tool);
        if tool == MarkTool::Counter && style.number == 0 {
            style.number = self.content.next_number().min(MAX_NUMBER);
        }
        let id = self.content.new_id();
        let drawing = Drawing::new(tool, style, seed(tool, id), from);
        self.gesture = Some(Gesture::Draw { id, drawing, selected: self.selected.take() });
        self.drag(at, MarkModifiers::default());
    }

    /// Takes hold of the selected mark or of one of its handles.
    pub fn grab(&mut self, part: MarkPart, at: MarkPoint) {
        self.finish();
        let (Some(from), Some((id, mark))) = (at.checked(), self.selected_mark()) else { return };
        let handle = match part {
            MarkPart::Body => None,
            MarkPart::Handle { index } => {
                let Some(handle) = mark.handles().into_iter().nth(index as usize) else { return };
                Some(handle)
            }
        };
        self.gesture = Some(Gesture::Change { id, before: mark.clone(), from, handle });
    }

    /// The pointer has moved while it is down.
    pub fn drag(&mut self, to: MarkPoint, modifiers: MarkModifiers) {
        let Some(to) = to.checked() else { return };
        let (id, mark) = match &mut self.gesture {
            Some(Gesture::Draw { id, drawing, .. }) => (*id, drawing.mark(to, modifiers)),
            Some(Gesture::Change { id, before, from, handle }) => {
                (*id, Some(changed(before, handle.as_ref(), to - *from, modifiers)))
            }
            None => return,
        };
        self.content.put(id, mark);
    }

    /// The pointer was released. Returns the new mark if one was drawn that is large enough to be meant. It is selected
    /// from now on, unless it is the line of a pen or a highlighter.
    pub fn finish(&mut self) -> Option<u64> {
        match self.gesture.take()? {
            Gesture::Draw { id, selected, .. } => {
                let Some(mark) = self.content.mark(id) else {
                    self.selected = selected;
                    return None;
                };
                let is_stroke = matches!(mark.tool, MarkTool::Pen | MarkTool::Highlighter);
                self.selected = (!is_stroke).then_some(id);
                self.remember(id, None, None);
                Some(id)
            }
            Gesture::Change { id, before, .. } => {
                self.remember(id, Some(before), None);
                None
            }
        }
    }

    /// Everything becomes what it was before the pointer went down.
    pub fn cancel(&mut self) {
        match self.gesture.take() {
            Some(Gesture::Draw { id, selected, .. }) => {
                self.content.put(id, None);
                self.selected = selected;
            }
            Some(Gesture::Change { id, before, .. }) => {
                self.content.put(id, Some(before));
            }
            None => {}
        }
    }

    /// Whether something is being drawn, moved or pulled.
    pub fn is_dragging(&self) -> bool {
        self.gesture.is_some()
    }
}

/// What becomes of a mark when the pointer that holds it, or one of its handles, goes some way.
fn changed(before: &Mark, handle: Option<&MarkHandle>, way: Vec2, modifiers: MarkModifiers) -> Mark {
    if let Some(handle) = handle {
        // Hardly anybody hits a handle exactly in its middle. It keeps its distance to the pointer.
        return before.pulled(handle, Point::from(handle.position) + way, modifiers);
    }
    let is_upright = way.y.abs() > way.x.abs();
    before.moved(match (modifiers.proportional, is_upright) {
        (false, _) => way,
        (true, false) => Vec2::new(way.x, 0.0),
        (true, true) => Vec2::new(0.0, way.y),
    })
}
