//! How large thumbnails are and where they go. The same rules as on macOS (`ThumbnailLayout`). Lengths are pixels.

use crate::geometry::{Area, Point, Size};
use crate::overlay::placement::pixels;

/// The largest thumbnail, and the smallest, which still has room for buttons. In points.
const LARGEST: (f32, f32) = (260.0, 180.0);
const SMALLEST: (f32, f32) = (120.0, 84.0);
/// Between two of them, and between them and the edges of the screen.
const GAP: f32 = 14.0;
const EDGE: f32 = 20.0;
const MOST: usize = 4;
/// Room for the shadow around one.
pub const SHADOW: f32 = 40.0;

/// The size of a picture that is shown completely.
pub fn fitted(content: Size, scale: f32) -> Size {
    let (width, height) = (content.width.max(1) as f32, content.height.max(1) as f32);
    let factor = (LARGEST.0 * scale / width).min(LARGEST.1 * scale / height).min(1.0);
    Size { width: ((width * factor).round() as i32).max(1), height: ((height * factor).round() as i32).max(1) }
}

/// The card that the picture lies on.
pub fn card(picture: Size, scale: f32) -> Size {
    let (width, height) = (pixels(SMALLEST.0, scale), pixels(SMALLEST.1, scale));
    Size { width: picture.width.max(width), height: picture.height.max(height) }
}

/// Whether there is room for a button in every corner.
pub fn has_room(card: Size, scale: f32) -> bool {
    card.width >= pixels(150.0, scale) && card.height >= pixels(100.0, scale)
}

/// From the newest at the bottom upwards. What does not fit is left out.
pub fn places(cards: &[Size], visible: Area, scale: f32, is_right: bool) -> Vec<Area> {
    let (edge, gap) = (pixels(EDGE, scale), pixels(GAP, scale));
    let mut bottom = visible.bottom - edge;
    let mut places = Vec::new();
    for size in cards.iter().take(MOST) {
        let top = bottom - size.height;
        if top < visible.top + edge {
            break;
        }
        let left = if is_right { visible.right - edge - size.width } else { visible.left + edge };
        places.push(Area::new(Point::new(left, top), *size));
        bottom = top - gap;
    }
    places
}

#[cfg(test)]
mod tests {
    use super::*;

    const VISIBLE: Area = Area { left: 0, top: 0, right: 1920, bottom: 1040 };

    #[test]
    fn pictures_shrink_but_never_grow() {
        assert_eq!(fitted(Size { width: 2600, height: 900 }, 1.0), Size { width: 260, height: 90 });
        assert_eq!(fitted(Size { width: 100, height: 3600 }, 1.0), Size { width: 5, height: 180 });
        assert_eq!(fitted(Size { width: 60, height: 40 }, 2.0), Size { width: 60, height: 40 });
        assert_eq!(card(Size { width: 60, height: 40 }, 2.0), Size { width: 240, height: 168 });
    }

    #[test]
    fn the_newest_lies_at_the_bottom() {
        let size = Size { width: 260, height: 180 };
        let places = places(&[size; 6], VISIBLE, 1.0, true);
        assert_eq!(places.len(), 4);
        assert_eq!(places[0], Area { left: 1640, top: 840, right: 1900, bottom: 1020 });
        assert_eq!(places[1].bottom, 826);
        assert_eq!(super::places(&[size], VISIBLE, 1.0, false)[0].left, 20);
        // A low screen has room for fewer.
        assert_eq!(super::places(&[size; 4], Area { bottom: 420, ..VISIBLE }, 1.0, true).len(), 2);
    }
}
