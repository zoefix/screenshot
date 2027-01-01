//! What of a picture stays bright when everything but its text gets dark.

use serde::Serialize;

use crate::area::Area;
use crate::picture_text::PictureText;

/// How far the light reaches beyond a line, as shares of its height: at both ends, and above and below it.
const ASIDE: f32 = 0.22;
const ABOVE: f32 = 0.12;
/// Of the corners, as a share of the height of what is lit.
const ROUNDNESS: f32 = 0.23;
/// One that has so much in common with a larger one is only a part of it.
const MOST_COMMON: f32 = 0.6;

/// A part of a picture with round corners, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Light {
    pub area: Area,
    pub radius: f32,
}

impl PictureText {
    /// One for each line and for each code, as far as they are in the picture. No two of them have anything in common,
    /// so they can be drawn in any way.
    pub fn lights(&self) -> Vec<Light> {
        let (width, height) = self.size();
        let whole = Area { x: 0.0, y: 0.0, width: width as f32, height: height as f32 };
        let lit = |area: Area| {
            let breadth = area.width.min(area.height);
            let (aside, above) = (ASIDE * breadth, ABOVE * breadth);
            let (width, height) = (area.width + 2.0 * aside, area.height + 2.0 * above);
            Area { x: area.x - aside, y: area.y - above, width, height }.shared_with(whole)
        };
        let areas = self.line_areas().into_iter().chain(self.codes().iter().map(|code| code.area));
        let areas = apart(areas.filter_map(lit).collect()).into_iter();
        areas.map(|area| Light { area, radius: ROUNDNESS * area.width.min(area.height) }).collect()
    }
}

/// Cuts areas where one lies on another, in the middle of what they have in common. Otherwise it would be drawn twice.
pub(crate) fn apart(mut areas: Vec<Area>) -> Vec<Area> {
    areas.sort_by(|a, b| a.y.total_cmp(&b.y));
    let tops: Vec<f32> = areas.iter().map(|area| area.y).collect();
    for index in 0..areas.len() {
        for next in index + 1..areas.len() {
            let (one, other) = (areas[index], areas[next]);
            // All others begin even further down.
            if tops[next] >= one.bottom() {
                break;
            }
            let Some(common) = one.shared_with(other) else { continue };
            if common.content() >= MOST_COMMON * one.content().min(other.content()) {
                let less = if one.content() < other.content() { index } else { next };
                areas[less].height = 0.0;
            } else if common.width >= common.height {
                let middle = common.y + common.height / 2.0;
                let is_above = one.y + one.bottom() <= other.y + other.bottom();
                let (upper, lower) = if is_above { (index, next) } else { (next, index) };
                areas[upper].height = middle - areas[upper].y;
                areas[lower] = Area { y: middle, height: areas[lower].bottom() - middle, ..areas[lower] };
            } else {
                let middle = common.x + common.width / 2.0;
                let is_left = one.x + one.right() <= other.x + other.right();
                let (left, right) = if is_left { (index, next) } else { (next, index) };
                areas[left].width = middle - areas[left].x;
                areas[right] = Area { x: middle, width: areas[right].right() - middle, ..areas[right] };
            }
        }
    }
    areas.retain(|area| area.width > 0.0 && area.height > 0.0);
    areas
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reading::{Code, Reading};
    use crate::testing::{line, reading};

    fn area(x: f32, y: f32, width: f32, height: f32) -> Area {
        Area { x, y, width, height }
    }

    fn common(areas: &[Area]) -> usize {
        let pairs =
            areas.iter().enumerate().flat_map(|(index, one)| areas[index + 1..].iter().map(move |other| (one, other)));
        pairs.filter(|(one, other)| one.shared_with(**other).is_some()).count()
    }

    #[test]
    fn the_light_reaches_a_little_further_than_the_text() {
        let code = Code { text: "a".into(), is_qr: true, area: area(1950.0, 1150.0, 50.0, 50.0) };
        let page = Reading { codes: vec![code], ..reading(vec![line("words", 100.0, 100.0)]) };
        let lights = PictureText::new(&page).lights();
        let [words, code] = lights[..] else { panic!("{lights:?}") };
        let close = |a: f32, b: f32| (a - b).abs() < 0.01;
        // 20 high and 50 wide.
        assert!(close(words.area.x, 95.6) && close(words.area.y, 97.6), "{words:?}");
        assert!(close(words.area.width, 58.8) && close(words.area.height, 24.8), "{words:?}");
        assert!(words.radius > 4.0 && words.radius < 7.0);
        // Nothing is beyond the edge of the picture.
        assert!(close(code.area.right(), 2000.0) && close(code.area.bottom(), 1200.0), "{code:?}");
    }

    #[test]
    fn what_lies_on_each_other_is_cut_in_the_middle() {
        let lines = apart(vec![area(0.0, 24.0, 80.0, 30.0), area(0.0, 0.0, 100.0, 30.0), area(0.0, 50.0, 90.0, 30.0)]);
        assert_eq!(lines, [area(0.0, 0.0, 100.0, 27.0), area(0.0, 27.0, 80.0, 25.0), area(0.0, 52.0, 90.0, 28.0)]);
        let beside = apart(vec![area(0.0, 0.0, 100.0, 30.0), area(90.0, 2.0, 100.0, 30.0)]);
        assert_eq!(beside, [area(0.0, 0.0, 95.0, 30.0), area(95.0, 2.0, 95.0, 30.0)]);
        let free = vec![area(0.0, 0.0, 10.0, 10.0), area(0.0, 10.0, 10.0, 10.0), area(10.0, 10.0, 10.0, 10.0)];
        assert_eq!(apart(free.clone()), free);
    }

    #[test]
    fn a_part_of_another_one_goes() {
        let whole = area(10.0, 10.0, 200.0, 60.0);
        assert_eq!(apart(vec![area(20.0, 20.0, 50.0, 20.0), whole]), [whole]);
        assert_eq!(apart(vec![whole, whole]), [whole]);
    }

    #[test]
    fn many_lines_are_all_apart() {
        let areas: Vec<Area> = (0..60)
            .map(|index| area((index * 37 % 90) as f32, (index * 11) as f32, 60.0 + (index * 13 % 70) as f32, 16.0))
            .collect();
        assert!(common(&areas) > 0);
        assert_eq!(common(&apart(areas)), 0);
    }
}
