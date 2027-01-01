//! How large thumbnails are and where they go, and where their buttons are. The same rules as on macOS
//! (`ThumbnailLayout`). Lengths are pixels, unless they say otherwise.

use super::Action;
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

/// Round buttons lie in the corners, and those with words in the middle. In points.
const ROUND: f32 = 26.0;
const MARGIN: f32 = 8.0;
const PILL: (f32, f32) = (92.0, 32.0);
const BADGE: f32 = 22.0;
/// From here on there is room for a button in every corner, and from here on for those in the middle as well.
const CORNERS: (f32, f32) = (150.0, 100.0);
const ROOMY: (f32, f32) = (190.0, 120.0);

/// How many pixels a picture may have, across and down.
pub fn largest(scale: f32) -> (u32, u32) {
    (pixels(LARGEST.0, scale) as u32, pixels(LARGEST.1, scale) as u32)
}

/// How large a picture of a movie is shown that has so many pixels. It fills the card as well as it can, but never gets
/// larger than it is.
pub fn fitted(movie: Size, scale: f32) -> Size {
    let (width, height) = (movie.width.max(1) as f32, movie.height.max(1) as f32);
    let (most_across, most_down) = (LARGEST.0 * scale, LARGEST.1 * scale);
    let factor = (most_across / width).min(most_down / height).min(1.0);
    Size { width: (width * factor).round().max(1.0) as i32, height: (height * factor).round().max(1.0) as i32 }
}

/// The card that the picture lies on.
pub fn card(picture: Size, scale: f32) -> Size {
    let (width, height) = (pixels(SMALLEST.0, scale), pixels(SMALLEST.1, scale));
    Size { width: picture.width.max(width), height: picture.height.max(height) }
}

/// What a card stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Content {
    /// Without a capture there is nothing that the editor could open.
    Image { has_capture: bool },
    /// It is in the user's folder already.
    Movie,
    /// A movie that is still on its way.
    Unfinished,
}

/// The buttons on a card of this size, each with its left and top edge, its width and its height. All of this is in
/// points. Whatever has no room is still in the menu. The lower left corner of a movie belongs to its length.
pub fn buttons(width: f32, height: f32, content: Content) -> Vec<(Action, [f32; 4])> {
    let (right, bottom) = (width - MARGIN - ROUND, height - MARGIN - ROUND);
    let round = |action, left: f32, top: f32| (action, [left, top, ROUND, ROUND]);
    let fits = |(wide, high): (f32, f32)| width >= wide && height >= high;
    let close = round(Action::Close, MARGIN, MARGIN);
    let second = match content {
        Content::Unfinished => return vec![close],
        Content::Movie => Action::Trim,
        Content::Image { .. } => Action::Save,
    };
    let mut buttons = vec![close, round(Action::Reveal, right, MARGIN)];
    if fits(ROOMY) {
        let (left, top) = ((width - PILL.0) / 2.0, (height - MARGIN) / 2.0 - PILL.1);
        buttons.push((Action::Copy, [left, top, PILL.0, PILL.1]));
        buttons.push((second, [left, top + PILL.1 + MARGIN, PILL.0, PILL.1]));
        buttons.push(round(if content == Content::Movie { Action::Delete } else { Action::Pin }, right, bottom));
        if content == (Content::Image { has_capture: true }) {
            buttons.push(round(Action::Edit, MARGIN, bottom));
        }
    } else if fits(CORNERS) && content == Content::Movie {
        buttons.push(round(Action::Trim, right, bottom));
    } else if fits(CORNERS) {
        buttons.push(round(Action::Copy, MARGIN, bottom));
        buttons.push(round(Action::Save, right, bottom));
    }
    buttons
}

/// Where the length of a movie stands, which is so wide, in points.
pub fn badge(height: f32, wide: f32) -> [f32; 4] {
    [MARGIN, height - MARGIN - BADGE, wide, BADGE]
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
    fn small_pictures_lie_on_a_larger_card() {
        assert_eq!(largest(1.5), (390, 270));
        assert_eq!(card(Size { width: 520, height: 300 }, 2.0), Size { width: 520, height: 300 });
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

    #[test]
    fn a_movie_fills_its_card_but_never_grows() {
        let size = |width, height| Size { width, height };
        assert_eq!(fitted(size(1920, 1080), 1.0), size(260, 146));
        assert_eq!(fitted(size(1080, 1920), 2.0), size(203, 360));
        assert_eq!(fitted(size(64, 32), 2.0), size(64, 32));
        assert_eq!(fitted(size(0, 0), 1.0), size(1, 1));
    }

    #[test]
    fn a_movie_can_be_cut_and_deleted() {
        let names = |width, height, content| -> Vec<Action> {
            buttons(width, height, content).into_iter().map(|(action, _)| action).collect()
        };
        use Action::*;
        assert_eq!(names(260.0, 146.0, Content::Movie), [Close, Reveal, Copy, Trim, Delete]);
        assert_eq!(names(150.0, 100.0, Content::Movie), [Close, Reveal, Trim]);
        assert_eq!(names(260.0, 146.0, Content::Unfinished), [Close], "there is nothing yet");
    }

    #[test]
    fn a_card_has_as_many_buttons_as_there_is_room_for() {
        let names = |width, height, has_capture| -> Vec<Action> {
            let buttons = buttons(width, height, Content::Image { has_capture });
            buttons.into_iter().map(|(action, _)| action).collect()
        };
        use Action::*;
        assert_eq!(names(260.0, 180.0, true), [Close, Reveal, Copy, Save, Pin, Edit]);
        assert_eq!(names(260.0, 180.0, false), [Close, Reveal, Copy, Save, Pin]);
        assert_eq!(names(160.0, 180.0, true), [Close, Reveal, Copy, Save]);
        assert_eq!(names(120.0, 84.0, true), [Close, Reveal]);
    }

    #[test]
    fn no_button_lies_on_another() {
        let sizes = [(190.0, 120.0), (260.0, 180.0), (150.0, 100.0), (120.0, 84.0)];
        let contents = [Content::Image { has_capture: true }, Content::Movie];
        for ((width, height), content) in sizes.into_iter().flat_map(|size| contents.map(|content| (size, content))) {
            let all = buttons(width, height, content);
            for (index, (_, [left, top, wide, high])) in all.iter().enumerate() {
                assert!(*left >= 0.0 && *top >= 0.0 && left + wide <= width && top + high <= height);
                for (_, other) in &all[index + 1..] {
                    let is_apart = left + wide <= other[0]
                        || other[0] + other[2] <= *left
                        || top + high <= other[1]
                        || other[1] + other[3] <= *top;
                    assert!(is_apart, "{width} x {height}");
                }
            }
        }
    }
}
