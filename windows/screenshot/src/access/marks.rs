//! Annotations the way somebody would tell about them: what each one is, what it says and where it is. The document
//! itself only knows what there is to paint, which is nothing at all for a spotlight.

use screenshot_model::{MarkArea, MarkDocument, MarkTool};
use serde_json::{Value, from_value};

#[derive(Debug, Clone, PartialEq)]
pub struct Mark {
    pub id: u64,
    pub tool: MarkTool,
    /// What is written in a text, the number of a counter, or the emoji of a stamp.
    pub words: Option<String>,
    /// In points of the document. Arrows and lines count as if they were as thin as can be.
    pub area: MarkArea,
}

/// Lines have no height, and nothing to put a frame around. In points.
const LEAST: f64 = 12.0;

impl Mark {
    /// Its area as left, top, width and height, large enough for a frame.
    pub fn frame(&self) -> [f32; 4] {
        let MarkArea { x, y, width, height } = self.area;
        let (wide, high) = (width.max(LEAST), height.max(LEAST));
        [x + (width - wide) / 2.0, y + (height - high) / 2.0, wide, high].map(|length| length as f32)
    }
}

/// The oldest first, which is also the order in which Tab goes through them.
pub fn list(document: &MarkDocument) -> Vec<Mark> {
    let saved: Value = serde_json::from_str(&document.to_json()).unwrap_or_default();
    saved["marks"].as_array().into_iter().flatten().filter_map(read).collect()
}

fn read(mark: &Value) -> Option<Mark> {
    let tool: MarkTool = from_value(mark["tool"].clone()).ok()?;
    let (style, text) = (&mark["style"], mark["text"].as_str());
    let words = match tool {
        MarkTool::Text => text.filter(|text| !text.is_empty()).map(str::to_owned),
        MarkTool::Counter => style["number"].as_u64().map(|number| number.to_string()),
        MarkTool::Stamp => style["stamp"].as_str().map(str::to_owned),
        _ => None,
    };
    let area = match from_value::<MarkArea>(mark["area"].clone()) {
        Ok(area) => area,
        Err(_) => around(tool, &from_value::<Vec<[f64; 2]>>(mark["points"].clone()).ok()?, style["size"].as_f64()?)?,
    };
    Some(Mark { id: mark["id"].as_u64()?, tool, words, area })
}

fn around(tool: MarkTool, points: &[[f64; 2]], size: f64) -> Option<MarkArea> {
    let (&[x, y], last) = (points.first()?, points.last()?);
    let square = |side: f64| MarkArea { x: x - side / 2.0, y: y - side / 2.0, width: side, height: side };
    Some(match tool {
        // Only the middle is known, and for a magnifier a point on its edge.
        MarkTool::Counter | MarkTool::Stamp => square(size),
        MarkTool::Magnifier => square(2.0 * (last[0] - x).hypot(last[1] - y)),
        _ => {
            let ends = |part: usize| {
                let along = points.iter().map(|point| point[part]);
                (along.clone().fold(f64::INFINITY, f64::min), along.fold(f64::NEG_INFINITY, f64::max))
            };
            let ((left, right), (top, bottom)) = (ends(0), ends(1));
            MarkArea { x: left, y: top, width: right - left, height: bottom - top }
        }
    })
}

#[cfg(test)]
mod tests {
    use screenshot_model::{MarkModifiers, MarkPoint, mark_style};

    use super::*;

    fn draw(document: &mut MarkDocument, tool: MarkTool, from: (f64, f64), to: (f64, f64)) -> Option<u64> {
        let at = |(x, y): (f64, f64)| MarkPoint { x, y };
        document.begin(tool, mark_style(tool), at(from));
        document.drag(at(to), MarkModifiers { proportional: false, from_center: false });
        document.finish()
    }

    #[test]
    fn everybody_can_tell_what_is_there() {
        let mut document = MarkDocument::new();
        draw(&mut document, MarkTool::Arrow, (100.0, 80.0), (40.0, 120.0)).expect("an arrow");
        draw(&mut document, MarkTool::Spotlight, (10.0, 10.0), (60.0, 50.0)).expect("a spotlight");
        let marks = list(&document);
        assert_eq!(marks.iter().map(|mark| mark.tool).collect::<Vec<_>>(), [MarkTool::Arrow, MarkTool::Spotlight]);
        assert_eq!(marks[0].area, MarkArea { x: 40.0, y: 80.0, width: 60.0, height: 40.0 });
        assert_eq!(marks[1].area, MarkArea { x: 10.0, y: 10.0, width: 50.0, height: 40.0 });
        assert!(marks[0].id < marks[1].id && marks.iter().all(|mark| mark.words.is_none()));
        assert_eq!(list(&MarkDocument::new()), []);
    }

    #[test]
    fn a_line_has_a_frame_as_well() {
        let mut document = MarkDocument::new();
        draw(&mut document, MarkTool::Arrow, (20.0, 50.0), (80.0, 50.0)).expect("an arrow");
        assert_eq!(list(&document)[0].frame(), [20.0, 44.0, 60.0, 12.0]);
    }

    #[test]
    fn some_say_something() {
        let mut document = MarkDocument::new();
        draw(&mut document, MarkTool::Counter, (50.0, 50.0), (50.0, 50.0)).expect("a counter");
        draw(&mut document, MarkTool::Stamp, (200.0, 50.0), (200.0, 50.0)).expect("a stamp");
        let text = draw(&mut document, MarkTool::Text, (50.0, 90.0), (50.0, 90.0)).expect("a text");
        document.set_text(text, "Here", 40.0, 24.0);
        let marks = list(&document);
        let words: Vec<_> = marks.iter().map(|mark| mark.words.as_deref().unwrap_or_default()).collect();
        assert_eq!(words, ["1", mark_style(MarkTool::Stamp).stamp.as_str(), "Here"]);
        let size = mark_style(MarkTool::Counter).size;
        assert_eq!((marks[0].area.x, marks[0].area.width), (50.0 - size / 2.0, size));
    }
}
