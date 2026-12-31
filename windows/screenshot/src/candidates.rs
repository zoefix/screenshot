//! What lies under the pointer: elements, then the window, then the monitor, each larger than the one before. The same rules
//! as on macOS (`Candidate.swift`).

use crate::geometry::{Area, Point};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Element,
    /// Its place in the list of windows.
    Window(usize),
    Monitor,
}

/// Something a click would select, on its monitor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Candidate {
    pub area: Area,
    pub kind: Kind,
}

/// Smaller elements can be reached with Shift+Tab, but they are not what a click means. In square points.
const SMALLEST: f64 = 9000.0;
/// Something as large as this part of its window is an empty spot of it, and a click there means the whole window.
const MOST_OF_WINDOW: f64 = 0.7;
/// An element that fills the window is the window.
const ALL_OF_WINDOW: f64 = 0.96;

fn content(area: Area) -> f64 {
    f64::from(area.width()) * f64::from(area.height())
}

/// Everything at a point, smallest first, and which of it a click means. `windows` are places on the monitor, the one in
/// front first, and `elements` finds the boxes around the point within an area.
pub fn at(
    point: Point,
    monitor: Area,
    scale: f32,
    windows: &[Area],
    elements: impl FnOnce(Area) -> Vec<Area>,
) -> (Vec<Candidate>, usize) {
    let window = windows.iter().position(|window| window.contains(point));
    let bounds = window.and_then(|index| windows[index].shared_with(monitor)).unwrap_or(monitor);
    let mut found: Vec<Candidate> = elements(bounds)
        .into_iter()
        .filter(|element| content(*element) <= content(bounds) * ALL_OF_WINDOW)
        .map(|area| Candidate { area, kind: Kind::Element })
        .collect();
    found.extend(window.map(|index| Candidate { area: bounds, kind: Kind::Window(index) }));
    found.push(Candidate { area: monitor, kind: Kind::Monitor });
    let most = if window.is_some() { content(bounds) * MOST_OF_WINDOW } else { f64::INFINITY };
    let least = SMALLEST * f64::from(scale) * f64::from(scale);
    let is_meant =
        |candidate: &Candidate| candidate.kind != Kind::Element || (least..most).contains(&content(candidate.area));
    let preferred = found.iter().position(is_meant).unwrap_or(found.len() - 1);
    (found, preferred)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MONITOR: Area = Area { left: 0, top: 0, right: 1920, bottom: 1080 };

    fn area(left: i32, top: i32, right: i32, bottom: i32) -> Area {
        Area { left, top, right, bottom }
    }

    #[test]
    fn a_click_means_the_smallest_thing_that_is_not_tiny() {
        let window = area(100, 100, 1100, 900);
        let boxes = [area(200, 200, 240, 220), area(150, 150, 500, 400), area(120, 120, 1080, 880), window];
        let (found, preferred) = at(Point::new(210, 210), MONITOR, 1.0, &[window], |bounds| {
            assert_eq!(bounds, window);
            boxes.to_vec()
        });
        // The last box is the window itself.
        assert_eq!(found.len(), 5);
        assert_eq!(found[preferred], Candidate { area: boxes[1], kind: Kind::Element });
        assert_eq!(found[3], Candidate { area: window, kind: Kind::Window(0) });
        assert_eq!(found[4], Candidate { area: MONITOR, kind: Kind::Monitor });
        // With two pixels in each point the same box counts as small.
        let (found, preferred) = at(Point::new(210, 210), MONITOR, 4.0, &[window], |_| boxes.to_vec());
        assert_eq!(found[preferred].kind, Kind::Window(0));
    }

    #[test]
    fn without_a_window_there_is_the_monitor() {
        let (found, preferred) = at(Point::new(5, 5), MONITOR, 1.0, &[area(50, 50, 90, 90)], |bounds| {
            assert_eq!(bounds, MONITOR);
            Vec::new()
        });
        assert_eq!((found.len(), preferred, found[0].kind), (1, 0, Kind::Monitor));
    }

    #[test]
    fn a_window_counts_as_far_as_it_is_on_the_monitor() {
        let (found, _) = at(Point::new(5, 5), MONITOR, 1.0, &[area(-300, -20, 500, 400)], |_| Vec::new());
        assert_eq!(found[0].area, area(0, 0, 500, 400));
    }
}
