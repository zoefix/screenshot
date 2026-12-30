//! What a document does as a whole. The shapes have tests of their own where they are made.

mod canvas;
mod changes;
mod drawing;
mod history;
mod saving;

use super::*;
use crate::selection::MarkModifiers;
use crate::style::{MarkTool, mark_style};

const TOOLS: [MarkTool; 11] = [
    MarkTool::Arrow,
    MarkTool::Rectangle,
    MarkTool::Ellipse,
    MarkTool::Pen,
    MarkTool::Highlighter,
    MarkTool::Text,
    MarkTool::Counter,
    MarkTool::Redaction,
    MarkTool::Spotlight,
    MarkTool::Magnifier,
    MarkTool::Stamp,
];

const FREE: MarkModifiers = MarkModifiers { proportional: false, from_center: false };
const PROPORTIONAL: MarkModifiers = MarkModifiers { proportional: true, from_center: false };
const FROM_CENTER: MarkModifiers = MarkModifiers { proportional: false, from_center: true };

fn point(x: f64, y: f64) -> MarkPoint {
    MarkPoint { x, y }
}

fn area(x: f64, y: f64, width: f64, height: f64) -> MarkArea {
    MarkArea { x, y, width, height }
}

/// Draws a mark in the style its tool starts with.
fn draw(document: &mut MarkDocument, tool: MarkTool, from: MarkPoint, to: MarkPoint) -> u64 {
    draw_in(document, tool, mark_style(tool), from, to)
}

/// A text says "Hello" and is 60 points wide and 24 high.
fn draw_in(document: &mut MarkDocument, tool: MarkTool, style: MarkStyle, from: MarkPoint, to: MarkPoint) -> u64 {
    document.begin(tool, style, from);
    document.drag(to, FREE);
    let id = document.finish().unwrap();
    if tool == MarkTool::Text {
        document.set_text(id, "Hello", 60.0, 24.0);
    }
    id
}

/// Takes hold of the selected mark at one point and lets go of it at another.
fn pull(document: &mut MarkDocument, part: MarkPart, from: MarkPoint, to: MarkPoint, modifiers: MarkModifiers) {
    document.grab(part, from);
    document.drag(to, modifiers);
    assert_eq!(document.finish(), None);
}

/// A picture with one mark of every tool side by side. Their identifiers go from 1 to 11.
fn everything() -> MarkDocument {
    let mut document = MarkDocument::for_picture(1200.0, 300.0);
    for (index, tool) in (0..).zip(TOOLS) {
        let x = 20.0 + 100.0 * f64::from(index);
        draw(&mut document, tool, point(x, 100.0), point(x + 60.0, 150.0));
    }
    document
}

fn ids(document: &MarkDocument) -> Vec<u64> {
    document.content.marks().map(|(id, _)| id).collect()
}

/// What there is to see of a document. Revisions are left out, because no two pictures have the same.
#[derive(Debug, PartialEq)]
struct Look {
    frame: Option<MarkFrame>,
    pictures: Vec<MarkPicture>,
    veil: Option<MarkVeil>,
}

fn look(document: &mut MarkDocument) -> Look {
    let pictures = document.marks().into_iter().map(|picture| MarkPicture { revision: 0, ..picture });
    let veil = document.veil().map(|veil| MarkVeil { revision: 0, ..veil });
    Look { frame: document.frame(), pictures: pictures.collect(), veil }
}

fn assert_finite(document: &mut MarkDocument) {
    let seen = format!("{:?} {:?}", look(document), document.selection());
    assert!(!seen.contains("NaN") && !seen.contains("inf"), "{seen}");
}
