//! The document of marks: everything that a platform can ask for.

mod gesture;
#[cfg(test)]
mod tests;

use std::fmt;

use kurbo::{Rect, Vec2};

use crate::content::Content;
use crate::frame::{MarkFrame, Motion};
use crate::geometry::{LIMIT, MarkArea, MarkPoint, bounded, placed_box};
use crate::history::{History, Repeat, Step};
use crate::label::{Label, MAX_TEXT};
use crate::mark::{Mark, Shape, seed};
use crate::picture::{MarkPicture, MarkVeil};
use crate::saved::MarkError;
use crate::selection::{MarkHit, MarkPart, MarkSelection};
use crate::style::{MarkStyle, MarkTool};
use gesture::Gesture;

/// How far a duplicate is moved away from the mark it comes from, in points.
const DUPLICATE: Vec2 = Vec2::new(12.0, 12.0);

/// Marks on an image. Whatever numbers come in, those in here are finite. While something is being drawn, moved or
/// pulled, every other change ends that first, as if the pointer had been released.
#[derive(Default)]
pub struct MarkDocument {
    content: Content,
    history: History,
    /// Stays when the mark is deleted, so undoing that brings it back selected.
    selected: Option<u64>,
    gesture: Option<Gesture>,
}

impl fmt::Debug for MarkDocument {
    /// Without the marks: what people write on their images does not belong in a log.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("MarkDocument").field("frame", &self.content.frame).finish_non_exhaustive()
    }
}

impl From<Content> for MarkDocument {
    fn from(content: Content) -> Self {
        Self { content, ..Self::default() }
    }
}

impl MarkDocument {
    /// An empty document without a frame. What its coordinates mean is the business of the caller.
    pub fn new() -> Self {
        Self::default()
    }

    /// An empty document for a picture of this size, which can be turned, flipped and cropped.
    pub fn for_picture(width: f64, height: f64) -> Self {
        Content::framed(MarkFrame::new(width, height)).into()
    }

    /// The same marks for a picture of this size. All of them move by the same distance and keep everything else, even
    /// their identifiers. There is nothing to undo in the new document.
    pub fn placed(&self, dx: f64, dy: f64, width: f64, height: f64) -> Self {
        let by = Vec2::new(dx, dy);
        let by = if by.is_finite() { by } else { Vec2::ZERO };
        self.content.placed(by, MarkFrame::new(width, height)).into()
    }

    pub fn from_json(text: &str) -> Result<Self, MarkError> {
        Content::from_json(text).map(Self::from)
    }

    /// The marks and the frame. The selection and the steps to undo are not part of it.
    pub fn to_json(&self) -> String {
        self.content.to_json()
    }

    /// Whether there are no marks. A text without characters does not count yet.
    pub fn is_empty(&self) -> bool {
        self.content.marks().next().is_none()
    }

    /// Everything there is to paint, in this order.
    pub fn marks(&self) -> Vec<MarkPicture> {
        self.content.pictures()
    }

    /// The darkness around the spotlights, if there are any. It lies above the highlights and below the normal marks.
    pub fn veil(&mut self) -> Option<MarkVeil> {
        self.content.veil()
    }

    /// What is at most `reach` away from a point: the handles of the selected mark come first, then the mark on top.
    /// Hollow shapes are hit only near their lines.
    pub fn hit(&self, at: MarkPoint, reach: f64) -> Option<MarkHit> {
        let (at, reach) = (at.checked()?, bounded(reach, 0.0, LIMIT, 0.0));
        let handle = self.selected_mark().and_then(|(id, mark)| Some((id, mark.handle_at(at, reach)?)));
        if let Some((id, handle)) = handle {
            return Some(MarkHit { id, part: MarkPart::Handle { index: handle.index } });
        }
        self.content.topmost(at, reach).map(|id| MarkHit { id, part: MarkPart::Body })
    }

    pub fn select(&mut self, id: Option<u64>) {
        self.finish();
        let id = id.filter(|&id| self.content.mark(id).is_some());
        if id != self.selected {
            self.selected = id;
            self.history.close();
        }
    }

    /// The selected mark. There is none while a new one is being drawn.
    pub fn selection(&self) -> Option<MarkSelection> {
        let (id, mark) = self.selected_mark()?;
        let (area, handles) = (mark.area().into(), mark.handles());
        Some(MarkSelection { id, tool: mark.tool, style: mark.style.clone(), area, handles })
    }

    /// Changes the style of the selected mark. Doing that again joins the step before.
    pub fn restyle(&mut self, style: MarkStyle) {
        self.finish();
        if let Some((id, mark)) = self.selected_mark() {
            let mark = mark.restyled(style);
            self.change(id, Some(mark), Some(Repeat::Restyle));
        }
    }

    /// Moves the selected mark. Doing that again joins the step before.
    pub fn nudge(&mut self, dx: f64, dy: f64) {
        self.finish();
        let by = Vec2::new(dx, dy);
        if let Some((id, mark)) = self.selected_mark().filter(|_| by.is_finite()) {
            let mark = mark.moved(by);
            self.change(id, Some(mark), Some(Repeat::Nudge));
        }
    }

    /// Makes another mark like this one, a little further down and to the right, and selects it.
    pub fn duplicate(&mut self, id: u64) -> Option<u64> {
        self.finish();
        let mark = self.content.mark(id).filter(|mark| !mark.is_unwritten() && !self.content.is_full())?;
        let mark = mark.moved(DUPLICATE);
        let id = self.content.new_id();
        let mark = Mark { seed: seed(mark.tool, id), ..mark };
        self.change(id, Some(mark), None);
        self.selected = Some(id);
        Some(id)
    }

    pub fn delete(&mut self, id: u64) {
        self.finish();
        self.change(id, None, None);
    }

    /// Deletes all marks.
    pub fn clear(&mut self) {
        self.finish();
        let marks = self.content.clear();
        if !marks.is_empty() {
            self.history.record(Step::Marks(marks), None);
        }
    }

    /// Covers places that somebody else has found with a redaction each, all in one step.
    pub fn cover(&mut self, places: &[MarkArea], style: &MarkStyle) {
        self.finish();
        let style = style.clone().fitted(MarkTool::Redaction);
        let mut added = Vec::new();
        for place in places.iter().map(|&place| Rect::from(place)).filter(|place| place.is_finite()) {
            let area = placed_box(place);
            if area.is_zero_area() || self.content.is_full() {
                continue;
            }
            let id = self.content.new_id();
            let seed = seed(MarkTool::Redaction, id);
            self.content.put(
                id,
                Some(Mark { tool: MarkTool::Redaction, style: style.clone(), shape: Shape::Area(area), seed }),
            );
            added.push((id, None));
        }
        if !added.is_empty() {
            self.selected = None;
            self.history.record(Step::Marks(added), None);
        }
    }

    /// What is written in a text, or nothing if this is none.
    pub fn text(&self, id: u64) -> Option<String> {
        self.label(id).map(|(_, label)| label.text.clone())
    }

    /// Writes a text. `width` and `height` are the room it takes when the platform draws it. An empty text deletes the
    /// mark.
    pub fn set_text(&mut self, id: u64, text: &str, width: f64, height: f64) {
        self.finish();
        let text = &text[..text.floor_char_boundary(MAX_TEXT)];
        if text.trim().is_empty() && self.label(id).is_some() {
            return self.delete(id);
        }
        let Some((mark, label)) = self.label(id) else { return };
        let is_new = label.text != text;
        let mark = Mark { shape: Shape::Text(label.with_text(text, width, height)), ..mark.clone() };
        if is_new {
            self.change(id, Some(mark), None);
        } else {
            self.content.put(id, Some(mark));
        }
    }

    /// Says how much room a text takes after its size has changed, or how much it will take while the user is still
    /// typing. This is no step to undo.
    pub fn measure(&mut self, id: u64, width: f64, height: f64) {
        let Some((mark, label)) = self.label(id) else { return };
        let mut label = label.clone();
        label.measure(width, height);
        let mark = Mark { shape: Shape::Text(label), ..mark.clone() };
        self.content.put(id, Some(mark));
    }

    /// Returns false if there was nothing to undo.
    pub fn undo(&mut self) -> bool {
        self.finish();
        self.history.undo(&mut self.content)
    }

    /// Returns false if there was nothing to redo.
    pub fn redo(&mut self) -> bool {
        self.finish();
        self.history.redo(&mut self.content)
    }

    pub fn can_undo(&self) -> bool {
        self.history.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    /// How the canvas is made from the picture, if the document is for one.
    pub fn frame(&self) -> Option<MarkFrame> {
        self.content.frame
    }

    /// Leaves only a part of the canvas. The area is in the coordinates of the marks, which stay where they are.
    pub fn crop(&mut self, area: MarkArea) {
        self.reframe(|frame| frame.cropped(area), None);
    }

    /// Turns the canvas and all marks by a quarter clockwise.
    pub fn rotate(&mut self) {
        self.reframe(|frame| Some(frame.moved(Motion::TurnRight)), Some(Motion::TurnRight));
    }

    /// Exchanges left and right of the canvas and of all marks.
    pub fn flip(&mut self) {
        self.reframe(|frame| Some(frame.moved(Motion::Flip)), Some(Motion::Flip));
    }

    fn reframe(&mut self, change: impl FnOnce(MarkFrame) -> Option<MarkFrame>, motion: Option<Motion>) {
        self.finish();
        let before = self.content.frame;
        let after = before.and_then(change);
        if let Some(frame) = after.filter(|_| after != before) {
            let back = self.content.apply(Step::Frame { frame, motion });
            self.history.record(back, None);
        }
    }

    fn selected_mark(&self) -> Option<(u64, &Mark)> {
        let id = self.selected?;
        Some((id, self.content.mark(id)?))
    }

    fn label(&self, id: u64) -> Option<(&Mark, &Label)> {
        let mark = self.content.mark(id)?;
        Some((mark, mark.label()?))
    }

    /// Puts a mark in the place of another one, or takes that away.
    fn change(&mut self, id: u64, mark: Option<Mark>, repeat: Option<Repeat>) {
        let before = self.content.put(id, mark);
        self.remember(id, before, repeat);
    }

    /// Makes a step out of what has happened to a mark, if anything has. An unwritten text is as good as none.
    fn remember(&mut self, id: u64, before: Option<Mark>, repeat: Option<Repeat>) {
        let before = before.filter(|mark| !mark.is_unwritten());
        let after = self.content.mark(id).filter(|mark| !mark.is_unwritten());
        if before.as_ref() != after {
            self.history.record(Step::Marks(vec![(id, before.map(Mark::settled))]), repeat);
        }
    }
}
