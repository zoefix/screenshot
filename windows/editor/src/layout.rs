//! Where the image lies in the window: in the middle as long as it fits, and with room around it for the tools.
//!
//! Lengths are those of the window, which is what people call pixels at 100%. Only the area and the room around it are in
//! points of the image.

use screenshot_model::{MarkArea, MarkPoint};
use serde::Serialize;

/// Room around the image. Below it float the tools.
const TOP: f64 = 36.0;
const SIDE: f64 = 44.0;
const BOTTOM: f64 = 132.0;
const SMALLEST: f64 = 0.05;
const LARGEST: f64 = 8.0;

/// What the look adds around the captured part, in points of the image.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Around {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Spot {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Layout {
    pub zoom: f64,
    /// As large as everything together. What does not fit can be scrolled.
    pub extent: (f64, f64),
    pub offset: (f64, f64),
    /// The finished image, and the captured part of it.
    pub canvas: Spot,
    pub content: Spot,
    /// The part of the document that is shown.
    area: MarkArea,
}

impl Layout {
    /// Without a zoom, as large as it fits, but never larger than it is.
    pub fn new(room: (f64, f64), area: MarkArea, around: Around, zoom: Option<f64>, offset: (f64, f64)) -> Self {
        let total = (area.width + around.left + around.right, area.height + around.top + around.bottom);
        let fitting = ((room.0 - 2.0 * SIDE) / total.0).min((room.1 - TOP - BOTTOM) / total.1).min(1.0);
        let zoom = zoom.unwrap_or(fitting).clamp(SMALLEST, LARGEST);
        let size = (total.0 * zoom, total.1 * zoom);
        let extent = (room.0.max(size.0 + 2.0 * SIDE), room.1.max(size.1 + TOP + BOTTOM));
        let within = |offset: f64, extent: f64, room: f64| offset.min(extent - room).max(0.0).round();
        let offset = (within(offset.0, extent.0, room.0), within(offset.1, extent.1, room.1));
        let x = ((extent.0 - size.0) / 2.0).round() - offset.0;
        let y = (TOP + (extent.1 - TOP - BOTTOM - size.1) / 2.0).round() - offset.1;
        let content = Spot {
            x: x + around.left * zoom,
            y: y + around.top * zoom,
            width: area.width * zoom,
            height: area.height * zoom,
        };
        Self { zoom, extent, offset, canvas: Spot { x, y, width: size.0, height: size.1 }, content, area }
    }

    /// The point of the image at a place in the window.
    pub fn point(&self, x: f64, y: f64) -> MarkPoint {
        MarkPoint {
            x: self.area.x + (x - self.content.x) / self.zoom,
            y: self.area.y + (y - self.content.y) / self.zoom,
        }
    }

    pub fn spot(&self, area: &MarkArea) -> Spot {
        Spot {
            x: self.content.x + (area.x - self.area.x) * self.zoom,
            y: self.content.y + (area.y - self.area.y) * self.zoom,
            width: area.width * self.zoom,
            height: area.height * self.zoom,
        }
    }

    /// How far to scroll with another zoom, so that a point of the image stays at a place in the window.
    pub fn offset_for(&self, point: MarkPoint, x: f64, y: f64) -> (f64, f64) {
        let spot = self.spot(&MarkArea { x: point.x, y: point.y, width: 0.0, height: 0.0 });
        (self.offset.0 + spot.x - x, self.offset.1 + spot.y - y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AREA: MarkArea = MarkArea { x: 10.0, y: 20.0, width: 400.0, height: 200.0 };
    const ROOM: (f64, f64) = (888.0, 568.0);

    #[test]
    fn a_small_image_lies_in_the_middle_as_it_is() {
        let layout = Layout::new(ROOM, AREA, Around::default(), None, (50.0, 50.0));
        assert_eq!((layout.zoom, layout.extent, layout.offset), (1.0, ROOM, (0.0, 0.0)));
        assert_eq!(layout.content, Spot { x: 244.0, y: 136.0, width: 400.0, height: 200.0 });
        assert_eq!(layout.point(244.0, 136.0), MarkPoint { x: 10.0, y: 20.0 });
    }

    #[test]
    fn a_large_one_gets_smaller_with_everything_around_it() {
        let around = Around { left: 100.0, top: 50.0, right: 100.0, bottom: 150.0 };
        let area = MarkArea { width: 1400.0, height: 300.0, ..AREA };
        let layout = Layout::new(ROOM, area, around, None, (0.0, 0.0));
        assert_eq!(layout.zoom, 0.5);
        assert_eq!((layout.canvas.width, layout.content.x - layout.canvas.x), (800.0, 50.0));
    }

    #[test]
    fn what_lies_under_the_pointer_stays_there() {
        let before = Layout::new(ROOM, AREA, Around::default(), None, (0.0, 0.0));
        let point = before.point(300.0, 200.0);
        let larger = Layout::new(ROOM, AREA, Around::default(), Some(6.0), (0.0, 0.0));
        let offset = larger.offset_for(point, 300.0, 200.0);
        let moved = Layout::new(ROOM, AREA, Around::default(), Some(6.0), offset);
        let now = moved.point(300.0, 200.0);
        assert!((now.x - point.x).abs() < 0.2 && (now.y - point.y).abs() < 0.2, "{now:?} instead of {point:?}");
        assert!(moved.extent.0 > ROOM.0);
    }
}
