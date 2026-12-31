//! Writes documents with every kind of mark. Each platform draws them, and the pictures have to look the same.
//!
//! cargo run -p screenshot-model --example scenes -- <folder>

use std::error::Error;
use std::fs;
use std::path::Path;

use screenshot_model::{
    MarkAlignment, MarkDocument, MarkFill, MarkLine, MarkModifiers, MarkPoint, MarkRedaction, MarkStyle, MarkTool,
    mark_style,
};

const RED: u32 = 0xFF453A;
const GREEN: u32 = 0x30D158;
const BLUE: u32 = 0x0A84FF;
const VIOLET: u32 = 0xBF5AF2;
const YELLOW: u32 = 0xFFE066;
const ORANGE: u32 = 0xFF9F0A;

/// Draws a mark through some points, the way a pointer would.
fn draw(document: &mut MarkDocument, tool: MarkTool, change: impl FnOnce(&mut MarkStyle), way: &[(f64, f64)]) -> u64 {
    let mut style = mark_style(tool);
    change(&mut style);
    let point = |&(x, y): &(f64, f64)| MarkPoint { x, y };
    document.begin(tool, style, point(&way[0]));
    for at in &way[1..] {
        document.drag(point(at), MarkModifiers { proportional: false, from_center: false });
    }
    document.finish().expect("a mark that is large enough")
}

fn arrows(document: &mut MarkDocument) {
    for (index, line) in [MarkLine::Arrow, MarkLine::Bent, MarkLine::Plain].into_iter().enumerate() {
        let y = 34.0 + 44.0 * index as f64;
        let color = [RED, GREEN, BLUE][index];
        draw(
            document,
            MarkTool::Arrow,
            |style| (style.line, style.color) = (line, color),
            &[(20.0, y), (104.0, y - 18.0)],
        );
        let width = 2.0 + 4.0 * index as f64;
        let way = [(220.0, y + 9.0), (130.0, y - 11.0)];
        draw(document, MarkTool::Arrow, |style| (style.line, style.color, style.width) = (line, color, width), &way);
    }
}

fn shapes(document: &mut MarkDocument) {
    for (index, fill) in [MarkFill::None, MarkFill::Tinted, MarkFill::Solid].into_iter().enumerate() {
        let left = 14.0 + 76.0 * index as f64;
        let color = [BLUE, VIOLET, ORANGE][index];
        let radius = [0.0, 8.0, 14.0][index];
        let area = [(left, 14.0), (left + 60.5, 66.25)];
        draw(
            document,
            MarkTool::Rectangle,
            |style| (style.fill, style.color, style.corner_radius) = (fill, color, radius),
            &area,
        );
        let area = [(left, 86.0), (left + 60.0, 142.0)];
        draw(document, MarkTool::Ellipse, |style| (style.fill, style.color, style.width) = (fill, color, 2.5), &area);
    }
}

fn strokes(document: &mut MarkDocument) {
    for (index, width) in [1.5, 4.0, 9.0].into_iter().enumerate() {
        let way: Vec<(f64, f64)> = (0..=60)
            .map(|step| {
                let x = f64::from(step) * 3.5;
                (14.0 + x, 34.0 + 46.0 * index as f64 + 14.0 * (x / 17.0).sin())
            })
            .collect();
        draw(document, MarkTool::Pen, |style| (style.color, style.width) = ([RED, GREEN, BLUE][index], width), &way);
    }
}

fn highlights(document: &mut MarkDocument) {
    for (index, color) in [YELLOW, GREEN, 0xFF8FB1].into_iter().enumerate() {
        let y = 30.0 + 48.0 * index as f64;
        let way = [(16.0, y), (90.0, y + 3.0), (160.0, y - 2.0), (222.0, y + 1.0)];
        draw(document, MarkTool::Highlighter, |style| (style.color, style.size) = (color, 18.0), &way);
    }
    // Two of them on top of each other get darker, like ink.
    draw(document, MarkTool::Highlighter, |style| style.size = 22.0, &[(120.0, 14.0), (122.0, 80.0), (118.0, 146.0)]);
}

fn redactions(document: &mut MarkDocument) {
    let modes = [MarkRedaction::Pixelate, MarkRedaction::Blur, MarkRedaction::Solid];
    for (index, mode) in modes.into_iter().enumerate() {
        let left = 12.0 + 76.0 * index as f64;
        let area = [(left, 24.0), (left + 64.0, 136.0)];
        draw(document, MarkTool::Redaction, |style| (style.redaction, style.color) = (mode, 0x1C1C1E), &area);
    }
}

fn spotlights(document: &mut MarkDocument) {
    draw(document, MarkTool::Spotlight, |_| {}, &[(24.0, 24.0), (130.0, 96.0)]);
    draw(document, MarkTool::Spotlight, |_| {}, &[(96.0, 64.0), (216.0, 140.0)]);
}

fn lenses(document: &mut MarkDocument) {
    draw(
        document,
        MarkTool::Redaction,
        |style| style.redaction = MarkRedaction::Solid,
        &[(150.0, 20.0), (200.0, 44.0)],
    );
    draw(document, MarkTool::Magnifier, |style| style.zoom = 2.0, &[(74.0, 82.0), (120.0, 82.0)]);
    draw(document, MarkTool::Magnifier, |style| style.zoom = 3.0, &[(178.0, 74.0), (212.0, 74.0)]);
}

fn words(document: &mut MarkDocument) {
    for (index, color) in [RED, BLUE, YELLOW].into_iter().enumerate() {
        let at = [(34.0 + 40.0 * index as f64, 34.0)];
        draw(document, MarkTool::Counter, |style| style.color = color, &at);
    }
    let alignments = [MarkAlignment::Leading, MarkAlignment::Center, MarkAlignment::Trailing];
    for (index, alignment) in alignments.into_iter().enumerate() {
        let at = [(16.0 + 76.0 * index as f64, 78.0)];
        let id = draw(
            document,
            MarkTool::Text,
            |style| (style.alignment, style.has_background, style.size) = (alignment, index != 1, 14.0),
            &at,
        );
        document.set_text(id, "Aurora\n12", 54.0, 36.0);
    }
}

fn everything(document: &mut MarkDocument) {
    draw(
        document,
        MarkTool::Redaction,
        |style| style.redaction = MarkRedaction::Pixelate,
        &[(14.0, 100.0), (92.0, 146.0)],
    );
    draw(document, MarkTool::Highlighter, |style| style.size = 16.0, &[(20.0, 30.0), (170.0, 32.0)]);
    draw(document, MarkTool::Spotlight, |style| style.strength = 0.4, &[(10.0, 10.0), (190.0, 150.0)]);
    draw(document, MarkTool::Rectangle, |style| style.fill = MarkFill::Tinted, &[(108.0, 56.0), (178.0, 104.0)]);
    draw(document, MarkTool::Arrow, |style| style.color = BLUE, &[(210.0, 136.0), (184.0, 108.0)]);
    draw(document, MarkTool::Magnifier, |_| {}, &[(60.0, 72.0), (92.0, 72.0)]);
}

fn main() -> Result<(), Box<dyn Error>> {
    let folder = std::env::args().nth(1).ok_or("name a folder")?;
    type Scene = (&'static str, fn(&mut MarkDocument));
    let scenes: [Scene; 9] = [
        ("arrows", arrows),
        ("shapes", shapes),
        ("strokes", strokes),
        ("highlights", highlights),
        ("redactions", redactions),
        ("spotlights", spotlights),
        ("lenses", lenses),
        ("words", words),
        ("everything", everything),
    ];
    for (name, scene) in scenes {
        let mut document = MarkDocument::new();
        scene(&mut document);
        document.select(None);
        fs::write(Path::new(&folder).join(format!("{name}.json")), document.to_json())?;
    }
    Ok(())
}
