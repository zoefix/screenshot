use kurbo::Point;

use super::*;
use crate::picture::{MarkCommand, MarkLevel};

#[test]
fn every_tool_goes_from_a_click_to_json_and_back() {
    for tool in TOOLS {
        let mut document = MarkDocument::new();
        let id = draw(&mut document, tool, point(50.0, 60.0), point(110.0, 100.0));
        let is_stroke = matches!(tool, MarkTool::Pen | MarkTool::Highlighter);
        let selected = document.selection().map(|selection| (selection.id, selection.tool));
        assert_eq!(selected, (!is_stroke).then_some((id, tool)));

        let seen = look(&mut document);
        let expected = if tool == MarkTool::Spotlight { (0, true) } else { (1, false) };
        assert_eq!((seen.pictures.len(), seen.veil.is_some()), expected, "{tool:?}");

        let mut read = MarkDocument::from_json(&document.to_json()).unwrap();
        assert_eq!(look(&mut read), seen);
        assert_eq!(read.to_json(), document.to_json());
        assert!(read.selection().is_none() && !read.can_undo());

        assert!(document.undo() && document.is_empty() && !document.can_undo(), "{tool:?} takes one step");
        assert!(document.redo() && !document.can_redo());
        assert_eq!(look(&mut document), seen);
    }
}

#[test]
fn a_click_is_enough_only_where_there_is_nothing_to_draw() {
    for tool in TOOLS {
        let mut document = MarkDocument::new();
        let first = draw(&mut document, MarkTool::Rectangle, point(10.0, 10.0), point(60.0, 60.0));
        let seen = look(&mut document);
        document.begin(tool, mark_style(tool), point(200.0, 200.0));
        document.drag(point(201.0, 201.0), FREE);
        let made = document.finish();
        let selected = document.selection().map(|selection| selection.id);
        if matches!(tool, MarkTool::Text | MarkTool::Counter | MarkTool::Stamp) {
            assert!(made.is_some() && made != Some(first) && selected == made, "{tool:?}");
        } else {
            assert_eq!((made, selected), (None, Some(first)), "{tool:?}");
            assert_eq!(look(&mut document), seen);
            assert!(document.undo() && !document.can_undo(), "{tool:?} leaves no step");
        }
    }
}

#[test]
fn a_new_mark_is_seen_while_it_is_large_enough() {
    let mut document = MarkDocument::new();
    let first = draw(&mut document, MarkTool::Ellipse, point(10.0, 10.0), point(60.0, 60.0));
    let seen = look(&mut document);
    document.begin(MarkTool::Rectangle, mark_style(MarkTool::Rectangle), point(100.0, 100.0));
    assert!(document.is_dragging() && document.selection().is_none());

    let mut revisions = Vec::new();
    for (x, y, count) in [(101.0, 101.0, 1), (140.0, 130.0, 2), (160.0, 130.0, 2), (102.0, 150.0, 1), (160.0, 130.0, 2)]
    {
        document.drag(point(x, y), FREE);
        let marks = document.marks();
        assert_eq!(marks.len(), count, "at {x}, {y}");
        revisions.extend(marks.get(1).map(|mark| mark.revision));
    }
    assert!(revisions.is_sorted_by(|before, after| before < after), "{revisions:?}");

    document.cancel();
    assert!(!document.is_dragging() && document.finish().is_none());
    assert_eq!(document.selection().map(|selection| selection.id), Some(first));
    assert_eq!(look(&mut document), seen);
}

#[test]
fn modifiers_count_only_while_they_are_held_down() {
    let mut document = MarkDocument::new();
    document.begin(MarkTool::Pen, mark_style(MarkTool::Pen), point(10.0, 10.0));
    for (x, y, modifiers, count) in
        [(40.0, 30.0, FREE, 2), (70.0, 10.0, FREE, 3), (100.0, 40.0, PROPORTIONAL, 2), (130.0, 10.0, FREE, 5)]
    {
        document.drag(point(x, y), modifiers);
        let marks = document.marks();
        let [MarkCommand::Stroke { path, .. }] = &marks[0].commands[..] else { panic!("{marks:?}") };
        assert_eq!(path.steps.len(), count, "at {x}, {y}");
    }
    document.cancel();

    document.begin(MarkTool::Rectangle, mark_style(MarkTool::Rectangle), point(100.0, 100.0));
    for (modifiers, expected) in [
        (FREE, area(100.0, 100.0, 60.0, 20.0)),
        (PROPORTIONAL, area(100.0, 100.0, 60.0, 60.0)),
        (FROM_CENTER, area(40.0, 80.0, 120.0, 40.0)),
        (FREE, area(100.0, 100.0, 60.0, 20.0)),
    ] {
        document.drag(point(160.0, 120.0), modifiers);
        let (_, mark) = document.content.marks().next().unwrap();
        assert_eq!(MarkArea::from(mark.area()), expected, "{modifiers:?}");
    }
}

#[test]
fn what_takes_only_a_click_follows_the_pointer_until_it_is_released() {
    for (tool, expected) in [
        (MarkTool::Text, area(80.0, 78.0, 60.0, 24.0)),
        (MarkTool::Counter, area(63.48, 73.48, 33.04, 33.04)),
        (MarkTool::Stamp, area(60.0, 70.0, 40.0, 40.0)),
    ] {
        let mut document = MarkDocument::new();
        draw(&mut document, tool, point(10.0, 10.0), point(80.0, 90.0));
        assert_eq!(document.selection().unwrap().area, expected, "{tool:?}");
    }
}

#[test]
fn counters_go_on_from_the_highest_one() {
    let place = |document: &mut MarkDocument, number: u32| {
        let style = MarkStyle { number, ..mark_style(MarkTool::Counter) };
        draw_in(document, MarkTool::Counter, style, point(50.0, 50.0), point(50.0, 50.0))
    };
    let numbers =
        |document: &MarkDocument| -> Vec<u32> { document.content.marks().map(|(_, mark)| mark.style.number).collect() };

    let mut document = MarkDocument::new();
    let first = place(&mut document, 0);
    place(&mut document, 0);
    place(&mut document, 0);
    assert_eq!(numbers(&document), [1, 2, 3]);
    document.delete(first);
    for number in [0, 40, 0] {
        place(&mut document, number);
    }
    assert_eq!(numbers(&document), [2, 3, 4, 40, 41]);

    document.restyle(MarkStyle { color: 0x0A84FF, ..mark_style(MarkTool::Counter) });
    assert_eq!(numbers(&document), [2, 3, 4, 40, 41], "another color is no other number");
    place(&mut document, 5000);
    place(&mut document, 0);
    assert_eq!(numbers(&document), [2, 3, 4, 40, 41, 999, 999]);
}

#[test]
fn paints_level_by_level_and_the_oldest_first() {
    let mut document = MarkDocument::new();
    for tool in [
        MarkTool::Arrow,
        MarkTool::Redaction,
        MarkTool::Highlighter,
        MarkTool::Spotlight,
        MarkTool::Text,
        MarkTool::Redaction,
        MarkTool::Pen,
        MarkTool::Highlighter,
    ] {
        draw(&mut document, tool, point(10.0, 10.0), point(80.0, 60.0));
    }
    let order: Vec<(u64, MarkLevel)> = document.marks().iter().map(|picture| (picture.id, picture.level)).collect();
    let expected = [
        (2, MarkLevel::Redaction),
        (6, MarkLevel::Redaction),
        (3, MarkLevel::Highlight),
        (8, MarkLevel::Highlight),
        (1, MarkLevel::Normal),
        (5, MarkLevel::Normal),
        (7, MarkLevel::Normal),
    ];
    assert_eq!(order, expected);
}

#[test]
fn one_veil_has_a_hole_for_every_spotlight() {
    let mut document = MarkDocument::new();
    assert_eq!(document.veil(), None);
    let mut shine = |strength: f64, x: f64| {
        let style = MarkStyle { strength, ..mark_style(MarkTool::Spotlight) };
        draw_in(&mut document, MarkTool::Spotlight, style, point(x, 10.0), point(x + 50.0, 60.0))
    };
    let (darker, _) = (shine(0.7, 10.0), shine(0.35, 100.0));

    let veil = document.veil().unwrap();
    assert_eq!(veil.opacity, 0.7);
    for (x, is_bright) in [(35.0, true), (80.0, false), (125.0, true)] {
        assert_eq!(veil.holes.contains(Point::new(x, 35.0)), is_bright, "at {x}");
    }
    draw(&mut document, MarkTool::Arrow, point(10.0, 10.0), point(90.0, 90.0));
    assert_eq!(document.veil(), Some(veil.clone()), "nothing about it has changed");

    document.delete(darker);
    let lighter = document.veil().unwrap();
    assert!(lighter.opacity == 0.35 && lighter.revision > veil.revision);
    document.undo();
    let again = document.veil().unwrap();
    assert!(again.opacity == 0.7 && again.holes == veil.holes && again.revision > lighter.revision);
}
