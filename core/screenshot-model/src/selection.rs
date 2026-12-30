//! What the user has got hold of.

use crate::geometry::{MarkArea, MarkPoint};
use crate::style::{MarkStyle, MarkTool};

/// What the keys that are held down while dragging ask for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MarkModifiers {
    /// Equal sides, or the same proportions as before; steps of 15° for arrows; straight lines for everything else.
    pub proportional: bool,
    /// The middle stays where it is.
    pub from_center: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkPart {
    Body,
    Handle { index: u32 },
}

/// What lies at a point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MarkHit {
    pub id: u64,
    pub part: MarkPart,
}

/// Where a handle sits on its mark, and so where it can be pulled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MarkHandle {
    pub index: u32,
    pub position: MarkPoint,
    pub direction: MarkDirection,
}

/// The selected mark.
#[derive(Debug, Clone, PartialEq)]
pub struct MarkSelection {
    pub id: u64,
    pub tool: MarkTool,
    pub style: MarkStyle,
    /// What the handles are on. Without any it is the box around everything but the shadow.
    pub area: MarkArea,
    pub handles: Vec<MarkHandle>,
}
