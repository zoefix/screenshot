//! Finds out which windows can be seen in an area, by looking at it in many places.

use crate::geometry::{Area, Point};

/// Places next to each other, and as many below each other.
const STEPS: i32 = 24;

/// A window on the desktop, as far as it matters for what can be seen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pane {
    pub place: Area,
    /// Something may shine through, so it hides nothing.
    pub is_clear: bool,
}

/// The numbers of the windows that can be seen, the one that shows most first. They come in the order of the desktop, the
/// one in front first. What is completely behind others is left out.
pub fn visible(area: Area, windows: &[Pane]) -> Vec<usize> {
    if area.is_empty() {
        return Vec::new();
    }
    let mut counts = vec![0_u32; windows.len()];
    for step in 0..STEPS * STEPS {
        // The middle of each field, whatever the size of the area.
        let along = |index: i32, from: i32, length: i32| from + ((2 * index + 1) * length) / (2 * STEPS);
        let place =
            Point::new(along(step % STEPS, area.left, area.width()), along(step / STEPS, area.top, area.height()));
        for (index, window) in windows.iter().enumerate().filter(|(_, window)| window.place.contains(place)) {
            counts[index] += 1;
            if !window.is_clear {
                break;
            }
        }
    }
    let mut seen: Vec<usize> = (0..windows.len()).filter(|&index| counts[index] > 0).collect();
    seen.sort_by_key(|&index| std::cmp::Reverse(counts[index]));
    seen
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pane(left: i32, top: i32, right: i32, bottom: i32) -> Pane {
        Pane { place: Area { left, top, right, bottom }, is_clear: false }
    }

    const AREA: Area = Area { left: 100, top: 100, right: 1100, bottom: 900 };

    #[test]
    fn what_shows_most_comes_first() {
        let windows = [pane(100, 100, 400, 900), pane(0, 0, 1920, 1080)];
        assert_eq!(visible(AREA, &windows), [1, 0]);
    }

    #[test]
    fn what_is_hidden_or_elsewhere_does_not_count() {
        let windows = [pane(0, 0, 1200, 1000), pane(300, 300, 500, 500), pane(1500, 0, 1900, 900)];
        assert_eq!(visible(AREA, &windows), [0]);
        assert_eq!(visible(AREA, &[]), [0_usize; 0]);
        assert_eq!(visible(Area::default(), &windows), [0_usize; 0]);
    }

    #[test]
    fn clear_windows_hide_nothing() {
        let clear = Pane { is_clear: true, ..pane(0, 0, 1920, 1080) };
        assert_eq!(visible(AREA, &[clear, pane(300, 300, 600, 600)]), [0, 1]);
    }
}
