//! How large pictures are after somebody has worked on them, and how long ones are shown in small.

use screenshot_editor::cut;
use screenshot_model::MarkFrame;
use screenshot_output::Shot;

/// What is left of a picture that was turned and cropped, in pixels. `whole` is its size before that.
pub fn size_of(frame: &MarkFrame, whole: (u32, u32), scale: f64) -> (u32, u32) {
    let (width, height) = if frame.turns.is_multiple_of(2) { whole } else { (whole.1, whole.0) };
    let along = |from: f64, length: f64, limit: u32| {
        let start = ((from * scale).round().max(0.0) as u32).min(limit.max(1) - 1);
        ((length * scale).round().max(1.0) as u32).min(limit.max(1) - start)
    };
    (along(frame.crop.x, frame.crop.width, width), along(frame.crop.y, frame.crop.height, height))
}

/// The first part of a long picture, half as long again as it is wide. All of it would be nothing but a thin line among
/// others.
pub fn beginning(shot: &Shot) -> Shot {
    let longest = f64::from((shot.width.min(shot.height) * 3 / 2).max(1));
    cut(shot, 0.0, 0.0, f64::from(shot.width).min(longest), f64::from(shot.height).min(longest))
}

#[cfg(test)]
mod tests {
    use screenshot_editor::turned;
    use screenshot_model::{MarkArea, MarkDocument};

    use super::*;

    fn shot(width: u32, height: u32) -> Shot {
        let pixels = vec![0; width as usize * height as usize * 4];
        Shot { pixels, width, height, scale: 2.0, is_shaped: false }
    }

    /// Nobody has to make the picture to know how large it gets.
    #[test]
    fn knows_the_size_that_the_editor_leaves() {
        let area = |x: f64, y: f64, width: f64, height: f64| MarkArea { x, y, width, height };
        for (turns, crop) in [
            (0, None),
            (1, None),
            (0, Some(area(0.25, 0.0, 10.25, 3.3))),
            (1, Some(area(1.0, 2.0, 5.0, 9.75))),
            (3, Some(area(0.0, 7.0, 9.0, 100.0))),
        ] {
            let mut document = MarkDocument::for_picture(20.0, 10.0);
            (0..turns).for_each(|_| document.rotate());
            crop.into_iter().for_each(|area| document.crop(area));
            let frame = document.frame().unwrap();
            let (turned, crop) = (turned(&shot(40, 20), frame.turns, frame.flipped), frame.crop);
            let left = cut(&turned, crop.x * 2.0, crop.y * 2.0, crop.width * 2.0, crop.height * 2.0);
            assert_eq!(size_of(&frame, (40, 20), 2.0), (left.width, left.height), "{turns} turns, {crop:?}");
        }
        // The file may have fewer pixels than somebody has written down.
        let frame = MarkDocument::for_picture(20.0, 10.0).frame().unwrap();
        assert_eq!(size_of(&frame, (1, 1), 2.0), (1, 1));
    }

    #[test]
    fn a_long_picture_is_shown_by_its_beginning() {
        for (whole, expected) in [((8, 90), (8, 12)), ((90, 8), (12, 8)), ((8, 6), (8, 6)), ((1, 9), (1, 1))] {
            let part = beginning(&shot(whole.0, whole.1));
            assert_eq!((part.width, part.height), expected);
        }
    }
}
