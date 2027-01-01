//! The marks the way somebody would tell about them: which there are, and where. The document itself only knows what there
//! is to paint, which is nothing at all for a spotlight.

use screenshot_model::{MarkArea, MarkDocument, MarkPoint};
use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Listed {
    pub id: u64,
    /// In the middle of the mark.
    pub middle: MarkPoint,
}

#[derive(Deserialize)]
struct Saved {
    marks: Vec<SavedMark>,
}

#[derive(Deserialize)]
struct SavedMark {
    id: u64,
    points: Option<Vec<[f64; 2]>>,
    area: Option<SavedArea>,
}

#[derive(Deserialize)]
struct SavedArea {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

/// The oldest first.
pub(crate) fn list(document: &MarkDocument) -> Vec<Listed> {
    let Ok(saved) = serde_json::from_str::<Saved>(&document.to_json()) else { return Vec::new() };
    let listed = |mark: SavedMark| {
        let middle = match (mark.area, mark.points) {
            (Some(SavedArea { x, y, width, height }), _) => middle(&MarkArea { x, y, width, height }),
            (None, Some(points)) => around(&points)?,
            (None, None) => return None,
        };
        Some(Listed { id: mark.id, middle })
    };
    saved.marks.into_iter().filter_map(listed).collect()
}

pub(crate) fn middle(area: &MarkArea) -> MarkPoint {
    MarkPoint { x: area.x + area.width / 2.0, y: area.y + area.height / 2.0 }
}

fn around(points: &[[f64; 2]]) -> Option<MarkPoint> {
    let side = |index: usize| {
        let values = points.iter().map(move |point| point[index]);
        Some((values.clone().reduce(f64::min)? + values.reduce(f64::max)?) / 2.0)
    };
    Some(MarkPoint { x: side(0)?, y: side(1)? })
}
