//! A few icons made of lines and rings. Nobody may take them for text, and no translation may touch them.

use screenshot_lettering::Frame;

use crate::sheet::Sheet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Archive,
    Battery,
    Bell,
    Bolt,
    Brush,
    Check,
    Chevron,
    Close,
    Flag,
    Folder,
    Forward,
    Gear,
    Hand,
    Heart,
    Keyboard,
    Lock,
    Maximize,
    Microphone,
    Minimize,
    Pencil,
    Plus,
    Reply,
    Search,
    Spark,
    Speaker,
    Trash,
}

/// Places are parts of the area, from its upper left corner.
enum Stroke {
    Line(f64, f64, f64, f64),
    /// The middle and the radius.
    Ring(f64, f64, f64),
    Disc(f64, f64, f64),
    /// The left and the upper edge, and the right and the lower one.
    Frame(f64, f64, f64, f64),
    Plate(f64, f64, f64, f64),
}

use Stroke::{Disc, Frame as Edge, Line, Plate, Ring};

fn strokes(icon: Icon) -> &'static [Stroke] {
    match icon {
        Icon::Archive => &[Edge(0.05, 0.12, 0.95, 0.38), Edge(0.12, 0.38, 0.88, 0.9), Line(0.38, 0.56, 0.62, 0.56)],
        Icon::Battery => &[Edge(0.0, 0.25, 0.88, 0.75), Plate(0.1, 0.36, 0.66, 0.64), Line(0.97, 0.42, 0.97, 0.58)],
        Icon::Bell => &[
            Line(0.5, 0.05, 0.5, 0.15),
            Line(0.25, 0.7, 0.25, 0.4),
            Line(0.25, 0.4, 0.5, 0.16),
            Line(0.5, 0.16, 0.75, 0.4),
            Line(0.75, 0.4, 0.75, 0.7),
            Line(0.1, 0.72, 0.9, 0.72),
            Disc(0.5, 0.88, 0.09),
        ],
        Icon::Bolt => &[Line(0.62, 0.04, 0.24, 0.55), Line(0.24, 0.55, 0.76, 0.45), Line(0.76, 0.45, 0.38, 0.96)],
        Icon::Brush => &[Line(0.92, 0.08, 0.45, 0.55), Disc(0.3, 0.72, 0.2)],
        Icon::Check => &[Line(0.08, 0.55, 0.38, 0.85), Line(0.38, 0.85, 0.92, 0.18)],
        Icon::Chevron => &[Line(0.35, 0.1, 0.7, 0.5), Line(0.7, 0.5, 0.35, 0.9)],
        Icon::Close => &[Line(0.1, 0.1, 0.9, 0.9), Line(0.9, 0.1, 0.1, 0.9)],
        Icon::Flag => &[
            Line(0.2, 0.05, 0.2, 0.95),
            Line(0.2, 0.1, 0.85, 0.1),
            Line(0.85, 0.1, 0.7, 0.32),
            Line(0.7, 0.32, 0.85, 0.55),
            Line(0.85, 0.55, 0.2, 0.55),
        ],
        Icon::Folder => &[Edge(0.05, 0.28, 0.95, 0.86), Line(0.08, 0.28, 0.16, 0.14), Line(0.16, 0.14, 0.42, 0.14)],
        Icon::Forward => &[
            Line(0.1, 0.8, 0.1, 0.45),
            Line(0.1, 0.45, 0.9, 0.45),
            Line(0.62, 0.16, 0.9, 0.45),
            Line(0.62, 0.74, 0.9, 0.45),
        ],
        Icon::Gear => &[
            Ring(0.5, 0.5, 0.32),
            Disc(0.5, 0.5, 0.12),
            Line(0.5, 0.02, 0.5, 0.18),
            Line(0.5, 0.82, 0.5, 0.98),
            Line(0.02, 0.5, 0.18, 0.5),
            Line(0.82, 0.5, 0.98, 0.5),
            Line(0.16, 0.16, 0.27, 0.27),
            Line(0.73, 0.73, 0.84, 0.84),
            Line(0.84, 0.16, 0.73, 0.27),
            Line(0.27, 0.73, 0.16, 0.84),
        ],
        Icon::Hand => &[
            Line(0.3, 0.6, 0.3, 0.2),
            Line(0.45, 0.55, 0.45, 0.08),
            Line(0.6, 0.55, 0.6, 0.12),
            Line(0.75, 0.6, 0.75, 0.25),
            Line(0.12, 0.5, 0.35, 0.85),
            Plate(0.3, 0.55, 0.75, 0.9),
        ],
        Icon::Heart => {
            &[Ring(0.3, 0.34, 0.24), Ring(0.7, 0.34, 0.24), Line(0.09, 0.46, 0.5, 0.92), Line(0.91, 0.46, 0.5, 0.92)]
        }
        Icon::Keyboard => &[
            Edge(0.0, 0.22, 1.0, 0.78),
            Disc(0.2, 0.4, 0.05),
            Disc(0.4, 0.4, 0.05),
            Disc(0.6, 0.4, 0.05),
            Disc(0.8, 0.4, 0.05),
            Line(0.25, 0.62, 0.75, 0.62),
        ],
        Icon::Lock => &[Plate(0.15, 0.45, 0.85, 0.95), Ring(0.5, 0.38, 0.25)],
        Icon::Maximize => &[Edge(0.05, 0.05, 0.95, 0.95)],
        Icon::Microphone => &[
            Plate(0.36, 0.05, 0.64, 0.58),
            Line(0.2, 0.45, 0.3, 0.7),
            Line(0.3, 0.7, 0.7, 0.7),
            Line(0.7, 0.7, 0.8, 0.45),
            Line(0.5, 0.7, 0.5, 0.95),
        ],
        Icon::Minimize => &[Line(0.05, 0.5, 0.95, 0.5)],
        Icon::Pencil => &[Edge(0.05, 0.2, 0.8, 0.95), Line(0.4, 0.6, 0.95, 0.05)],
        Icon::Plus => &[Disc(0.5, 0.5, 0.48)],
        Icon::Reply => &[
            Line(0.9, 0.8, 0.9, 0.45),
            Line(0.9, 0.45, 0.1, 0.45),
            Line(0.38, 0.16, 0.1, 0.45),
            Line(0.38, 0.74, 0.1, 0.45),
        ],
        Icon::Search => &[Ring(0.42, 0.42, 0.34), Line(0.67, 0.67, 0.95, 0.95)],
        Icon::Spark => &[Line(0.5, 0.0, 0.5, 1.0), Line(0.0, 0.5, 1.0, 0.5), Disc(0.5, 0.5, 0.22)],
        Icon::Speaker => &[
            Plate(0.05, 0.35, 0.3, 0.65),
            Line(0.32, 0.5, 0.55, 0.15),
            Line(0.55, 0.15, 0.55, 0.85),
            Line(0.55, 0.85, 0.32, 0.5),
            Line(0.75, 0.3, 0.75, 0.7),
        ],
        Icon::Trash => &[
            Line(0.08, 0.2, 0.92, 0.2),
            Line(0.38, 0.08, 0.62, 0.08),
            Line(0.18, 0.2, 0.26, 0.94),
            Line(0.82, 0.2, 0.74, 0.94),
            Line(0.26, 0.94, 0.74, 0.94),
            Line(0.5, 0.38, 0.5, 0.76),
        ],
    }
}

pub fn draw(sheet: &mut Sheet, icon: Icon, area: Frame, color: u32) {
    let side = area.width().min(area.height());
    let (left, top) = (area.middle_x() - side / 2.0, area.middle_y() - side / 2.0);
    let at = |x: f64, y: f64| (left + x * side, top + y * side);
    let thick = (0.085 * side).max(1.0);
    for stroke in strokes(icon) {
        match *stroke {
            Line(x, y, end_x, end_y) => sheet.line(at(x, y), at(end_x, end_y), thick, color),
            Ring(x, y, radius) => sheet.ring(at(x, y), radius * side, Some(thick), color),
            Disc(x, y, radius) => sheet.ring(at(x, y), radius * side, None, color),
            Edge(x, y, right, bottom) => sheet.stroke(between(at(x, y), at(right, bottom)), color, 0.08 * side, thick),
            Plate(x, y, right, bottom) => sheet.fill(between(at(x, y), at(right, bottom)), color, 0.08 * side, 1.0),
        }
    }
}

fn between((left, top): (f64, f64), (right, bottom): (f64, f64)) -> Frame {
    Frame { left, top, right, bottom }
}
