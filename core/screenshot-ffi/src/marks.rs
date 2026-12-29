//! The document of marks, exported through UniFFI.
//!
//! The types belong to the model. Their declarations are repeated here only to describe them to UniFFI.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use screenshot_model::{
    MarkAlignment, MarkArea, MarkCommand, MarkDirection, MarkError, MarkFill, MarkFrame, MarkHandle, MarkHit,
    MarkLevel, MarkLine, MarkModifiers, MarkPart, MarkPath, MarkPicture, MarkPoint, MarkRedaction, MarkSelection,
    MarkStep, MarkStyle, MarkTool, MarkVeil,
};

/// A position in points. y grows down, and what the origin is, is the business of the caller.
#[uniffi::remote(Record)]
pub struct MarkPoint {
    pub x: f64,
    pub y: f64,
}

/// A box in points.
#[uniffi::remote(Record)]
pub struct MarkArea {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[uniffi::remote(Enum)]
pub enum MarkTool {
    /// Arrows, and lines without a head.
    Arrow,
    Rectangle,
    Ellipse,
    Pen,
    Highlighter,
    Text,
    /// A number in a circle.
    Counter,
    /// Makes a part of the image unreadable.
    Redaction,
    /// Leaves a part of the image bright and darkens the rest.
    Spotlight,
    Magnifier,
    /// An emoji.
    Stamp,
}

#[uniffi::remote(Enum)]
pub enum MarkLine {
    /// A straight arrow.
    Arrow,
    /// An arrow in a bow.
    Bent,
    /// A straight line without a head.
    Plain,
}

#[uniffi::remote(Enum)]
pub enum MarkFill {
    /// Only an outline.
    None,
    /// An outline around a faint fill.
    Tinted,
    /// Only a fill.
    Solid,
}

#[uniffi::remote(Enum)]
pub enum MarkAlignment {
    Leading,
    Center,
    Trailing,
}

#[uniffi::remote(Enum)]
pub enum MarkRedaction {
    Pixelate,
    Blur,
    Solid,
}

/// How a mark looks. One record for all tools, each uses the part it needs. Lengths are points.
#[uniffi::remote(Record)]
pub struct MarkStyle {
    /// `0xRRGGBB`
    pub color: u32,
    /// Of lines.
    pub width: f64,
    /// The font size of a text, the diameter of a counter, the height of a stamp, the thickness of a highlighter.
    pub size: f64,
    pub line: MarkLine,
    pub fill: MarkFill,
    pub corner_radius: f64,
    /// Whether a text stands on a filled shape instead of on the image itself.
    pub has_background: bool,
    pub alignment: MarkAlignment,
    pub redaction: MarkRedaction,
    /// 0 to 1: that of a redaction, or the darkness around spotlights.
    pub strength: f64,
    /// How many times larger a magnifier shows things.
    pub zoom: f64,
    /// An emoji.
    pub stamp: String,
    /// What a counter shows. 0 means one more than the highest counter so far.
    pub number: u32,
}

/// What a tool draws with until something else is chosen.
#[uniffi::export]
pub fn mark_style(tool: MarkTool) -> MarkStyle {
    screenshot_model::mark_style(tool)
}

/// What the keys that are held down while dragging ask for.
#[uniffi::remote(Record)]
pub struct MarkModifiers {
    /// Equal sides, or the same proportions as before; steps of 15° for arrows; straight lines for everything else.
    pub proportional: bool,
    /// The middle stays where it is.
    pub from_center: bool,
}

#[uniffi::remote(Enum)]
pub enum MarkPart {
    Body,
    Handle { index: u32 },
}

/// What lies at a point.
#[uniffi::remote(Record)]
pub struct MarkHit {
    pub id: u64,
    pub part: MarkPart,
}

/// Where a handle sits on its mark, and so where it can be pulled.
#[uniffi::remote(Enum)]
pub enum MarkDirection {
    TopLeft,
    Top,
    TopRight,
    Right,
    BottomRight,
    Bottom,
    BottomLeft,
    Left,
    Any,
}

#[uniffi::remote(Record)]
pub struct MarkHandle {
    pub index: u32,
    pub position: MarkPoint,
    pub direction: MarkDirection,
}

/// The selected mark.
#[uniffi::remote(Record)]
pub struct MarkSelection {
    pub id: u64,
    pub tool: MarkTool,
    pub style: MarkStyle,
    /// What the handles are on. Without any it is the box around everything but the shadow.
    pub area: MarkArea,
    pub handles: Vec<MarkHandle>,
}

#[uniffi::remote(Enum)]
pub enum MarkStep {
    Move { to: MarkPoint },
    Line { to: MarkPoint },
    Curve { control1: MarkPoint, control2: MarkPoint, to: MarkPoint },
    Close,
}

#[uniffi::remote(Record)]
pub struct MarkPath {
    pub steps: Vec<MarkStep>,
    /// Where parts of the path overlap, an even number of them makes a hole. Otherwise there are no holes.
    pub even_odd: bool,
}

/// Something to paint, one after the other. Lengths are points, colors `0xRRGGBB`. With `multiply` a color darkens what
/// is below it, as ink does.
#[uniffi::remote(Enum)]
pub enum MarkCommand {
    Fill {
        path: MarkPath,
        color: u32,
        opacity: f64,
        multiply: bool,
        shadow: bool,
    },
    Stroke {
        path: MarkPath,
        color: u32,
        opacity: f64,
        width: f64,
        /// Round ends. Otherwise they are cut straight. Corners are round either way.
        round: bool,
        multiply: bool,
        shadow: bool,
    },
    /// The first line begins at the top of the area. An area for a single line is as high as the line.
    Text {
        area: MarkArea,
        text: String,
        size: f64,
        color: u32,
        alignment: MarkAlignment,
        shadow: bool,
    },
    /// Replaces the pixels of the image for good.
    Redact {
        area: MarkArea,
        mode: MarkRedaction,
        /// 0 to 1.
        strength: f64,
        /// Belongs to the mark and never changes, so a redaction looks the same every time it is painted.
        seed: u64,
        /// Of a solid redaction.
        color: u32,
    },
    /// Shows a part of the image enlarged in an ellipse.
    Magnify {
        from: MarkArea,
        to: MarkArea,
    },
}

/// Marks are painted level by level, and the older ones of a level first.
#[uniffi::remote(Enum)]
pub enum MarkLevel {
    Redaction,
    Highlight,
    Normal,
}

/// A mark as it is painted.
#[uniffi::remote(Record)]
pub struct MarkPicture {
    pub id: u64,
    /// Another one whenever the commands change, and only then. None is ever used twice.
    pub revision: u64,
    pub level: MarkLevel,
    /// Everything that is painted lies inside, shadows included. In whole points.
    pub area: MarkArea,
    pub commands: Vec<MarkCommand>,
}

/// Darkens the whole image except for the holes.
#[uniffi::remote(Record)]
pub struct MarkVeil {
    /// As that of a picture.
    pub revision: u64,
    /// Of black.
    pub opacity: f64,
    /// One for each spotlight. Where some of them overlap is a hole as well.
    pub holes: MarkPath,
}

/// How a canvas is made from a picture: first the picture is turned, then flipped, then cropped. In points. Marks are
/// in the coordinates of the whole canvas. Cropping only chooses a part of it, so it moves none of them.
#[uniffi::remote(Record)]
pub struct MarkFrame {
    /// The size of the picture as it was.
    pub width: f64,
    pub height: f64,
    /// Quarters clockwise, 0 to 3.
    pub turns: u32,
    /// Whether left and right have changed places.
    pub flipped: bool,
    /// The part that is left, in the coordinates after turning and flipping.
    pub crop: MarkArea,
}

/// Why there is no document.
#[uniffi::remote(Error)]
pub enum MarkError {
    /// This is no document of marks, or one that is larger than any that the app would write.
    Malformed,
}

/// Marks on an image. Any thread may use it at any time. Whatever numbers come in, those in here are finite. While
/// something is being drawn, moved or pulled, every other change ends that first, as if the pointer had been released.
#[derive(Debug, Default, uniffi::Object)]
pub struct MarkDocument {
    model: Mutex<screenshot_model::MarkDocument>,
}

impl MarkDocument {
    fn model(&self) -> MutexGuard<'_, screenshot_model::MarkDocument> {
        self.model.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl From<screenshot_model::MarkDocument> for MarkDocument {
    fn from(model: screenshot_model::MarkDocument) -> Self {
        Self { model: Mutex::new(model) }
    }
}

#[uniffi::export]
impl MarkDocument {
    /// An empty document without a frame. What its coordinates mean is the business of the caller.
    #[uniffi::constructor]
    pub fn new() -> Self {
        Self::default()
    }

    /// An empty document for a picture of this size, which can be turned, flipped and cropped.
    #[uniffi::constructor]
    pub fn for_picture(width: f64, height: f64) -> Self {
        screenshot_model::MarkDocument::for_picture(width, height).into()
    }

    #[uniffi::constructor]
    pub fn from_json(text: &str) -> Result<Self, MarkError> {
        screenshot_model::MarkDocument::from_json(text).map(Self::from)
    }

    /// The marks and the frame. The selection and the steps to undo are not part of it.
    pub fn to_json(&self) -> String {
        self.model().to_json()
    }

    /// The same marks for a picture of this size. All of them move by the same distance and keep everything else, even
    /// their identifiers. There is nothing to undo in the new document.
    pub fn placed(&self, dx: f64, dy: f64, width: f64, height: f64) -> Arc<Self> {
        Arc::new(self.model().placed(dx, dy, width, height).into())
    }

    /// Whether there are no marks. A text without characters does not count yet.
    pub fn is_empty(&self) -> bool {
        self.model().is_empty()
    }

    /// Everything there is to paint, in this order.
    pub fn marks(&self) -> Vec<MarkPicture> {
        self.model().marks()
    }

    /// The darkness around the spotlights, if there are any. It lies above the highlights and below the normal marks.
    pub fn veil(&self) -> Option<MarkVeil> {
        self.model().veil()
    }

    /// Starts a new mark. It appears as soon as it is large enough to be meant.
    pub fn begin(&self, tool: MarkTool, style: MarkStyle, at: MarkPoint) {
        self.model().begin(tool, style, at);
    }

    /// The pointer has moved while it is down.
    pub fn drag(&self, to: MarkPoint, modifiers: MarkModifiers) {
        self.model().drag(to, modifiers);
    }

    /// The pointer was released. Returns the new mark if one was drawn that is large enough to be meant. It is selected
    /// from now on, unless it is the line of a pen or a highlighter.
    pub fn finish(&self) -> Option<u64> {
        self.model().finish()
    }

    /// Everything becomes what it was before the pointer went down.
    pub fn cancel(&self) {
        self.model().cancel();
    }

    /// Whether something is being drawn, moved or pulled.
    pub fn is_dragging(&self) -> bool {
        self.model().is_dragging()
    }

    /// What is at most `reach` away from a point: the handles of the selected mark come first, then the mark on top.
    /// Hollow shapes are hit only near their lines.
    pub fn hit(&self, at: MarkPoint, reach: f64) -> Option<MarkHit> {
        self.model().hit(at, reach)
    }

    pub fn select(&self, id: Option<u64>) {
        self.model().select(id);
    }

    /// The selected mark. There is none while a new one is being drawn.
    pub fn selection(&self) -> Option<MarkSelection> {
        self.model().selection()
    }

    /// Takes hold of the selected mark or of one of its handles.
    pub fn grab(&self, part: MarkPart, at: MarkPoint) {
        self.model().grab(part, at);
    }

    /// Changes the style of the selected mark. Doing that again joins the step before.
    pub fn restyle(&self, style: MarkStyle) {
        self.model().restyle(style);
    }

    /// Moves the selected mark. Doing that again joins the step before.
    pub fn nudge(&self, dx: f64, dy: f64) {
        self.model().nudge(dx, dy);
    }

    /// Makes another mark like this one, a little further down and to the right, and selects it.
    pub fn duplicate(&self, id: u64) -> Option<u64> {
        self.model().duplicate(id)
    }

    pub fn delete(&self, id: u64) {
        self.model().delete(id);
    }

    /// Deletes all marks.
    pub fn clear(&self) {
        self.model().clear();
    }

    /// Covers places that somebody else has found with a redaction each, all in one step.
    pub fn cover(&self, places: Vec<MarkArea>, style: &MarkStyle) {
        self.model().cover(&places, style);
    }

    /// What is written in a text, or nothing if this is none.
    pub fn text(&self, id: u64) -> Option<String> {
        self.model().text(id)
    }

    /// Writes a text. `width` and `height` are the room it takes when the platform draws it. An empty text deletes the
    /// mark.
    pub fn set_text(&self, id: u64, text: &str, width: f64, height: f64) {
        self.model().set_text(id, text, width, height);
    }

    /// Says how much room a text takes after its size has changed, or how much it will take while the user is still
    /// typing. This is no step to undo.
    pub fn measure(&self, id: u64, width: f64, height: f64) {
        self.model().measure(id, width, height);
    }

    /// Returns false if there was nothing to undo.
    pub fn undo(&self) -> bool {
        self.model().undo()
    }

    /// Returns false if there was nothing to redo.
    pub fn redo(&self) -> bool {
        self.model().redo()
    }

    pub fn can_undo(&self) -> bool {
        self.model().can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.model().can_redo()
    }

    /// How the canvas is made from the picture, if the document is for one.
    pub fn frame(&self) -> Option<MarkFrame> {
        self.model().frame()
    }

    /// Leaves only a part of the canvas. The area is in the coordinates of the marks, which stay where they are.
    pub fn crop(&self, area: MarkArea) {
        self.model().crop(area);
    }

    /// Turns the canvas and all marks by a quarter clockwise.
    pub fn rotate(&self) {
        self.model().rotate();
    }

    /// Exchanges left and right of the canvas and of all marks.
    pub fn flip(&self) {
        self.model().flip();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    fn click(document: &MarkDocument) -> Option<u64> {
        document.begin(MarkTool::Stamp, mark_style(MarkTool::Stamp), MarkPoint { x: 50.0, y: 50.0 });
        document.finish()
    }

    #[test]
    fn every_thread_may_draw() {
        let document = MarkDocument::new();
        thread::scope(|scope| {
            for _ in 0..8 {
                scope.spawn(|| {
                    for _ in 0..50 {
                        click(&document);
                    }
                });
            }
        });
        assert_eq!(document.marks().len(), 400);
    }

    #[test]
    fn a_placed_document_goes_its_own_way() {
        let document = MarkDocument::new();
        let id = click(&document).unwrap();
        let placed = document.placed(10.0, 20.0, 400.0, 250.0);
        document.delete(id);
        assert!(document.is_empty() && document.frame().is_none());
        assert!(placed.text(id).is_none() && placed.frame().is_some());

        let read = MarkDocument::from_json(&placed.to_json()).unwrap();
        read.select(Some(id));
        assert_eq!(read.selection().unwrap().area, MarkArea { x: 40.0, y: 50.0, width: 40.0, height: 40.0 });
        assert_eq!(MarkDocument::from_json("{}").unwrap_err(), MarkError::Malformed);
    }
}
