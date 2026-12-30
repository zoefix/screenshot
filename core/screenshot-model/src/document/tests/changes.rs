use super::*;
use crate::geometry::snap;
use crate::picture::MarkCommand;
use crate::selection::{MarkDirection, MarkHandle};
use crate::style::{MarkFill, MarkLine};

fn body(id: u64) -> Option<MarkHit> {
    Some(MarkHit { id, part: MarkPart::Body })
}

fn handle(id: u64, index: u32) -> Option<MarkHit> {
    Some(MarkHit { id, part: MarkPart::Handle { index } })
}

fn selected(document: &MarkDocument) -> MarkSelection {
    document.selection().unwrap()
}

/// Pulls a handle of the selected mark from where it is to another point.
fn pull_handle(document: &mut MarkDocument, index: usize, to: MarkPoint, modifiers: MarkModifiers) {
    let MarkHandle { index, position, .. } = selected(document).handles[index];
    pull(document, MarkPart::Handle { index }, position, to, modifiers);
}

#[test]
fn covering_several_places_is_one_step() {
    let mut document = MarkDocument::new();
    let arrow = draw(&mut document, MarkTool::Arrow, point(0.0, 0.0), point(80.0, 40.0));
    let style = MarkStyle { strength: 0.9, ..mark_style(MarkTool::Redaction) };
    let places = [
        area(10.0, 10.0, 60.0, 20.0),
        area(f64::NAN, 0.0, 5.0, 5.0),
        area(10.0, 50.0, 40.0, 20.0),
        area(9.0, 9.0, 0.0, 4.0),
    ];
    document.cover(&places, &style);
    let covered: Vec<MarkCommand> = document.marks().into_iter().take(2).flat_map(|mark| mark.commands).collect();
    for (command, place) in covered.iter().zip([places[0], places[2]]) {
        assert!(
            matches!(command, MarkCommand::Redact { area, strength, .. } if *area == place && *strength == 0.9),
            "{command:?}"
        );
    }
    assert_eq!((document.marks().len(), document.selection()), (3, None));
    assert!(document.undo());
    assert_eq!(document.marks().iter().map(|mark| mark.id).collect::<Vec<_>>(), [arrow]);
    assert!(document.redo());
    assert_eq!(document.marks().len(), 3);
    document.cover(&[area(0.0, 0.0, f64::INFINITY, 3.0)], &style);
    assert!(document.undo() && document.undo() && !document.can_undo(), "nothing was covered the second time");
}

#[test]
fn hollow_shapes_are_hit_only_near_their_line() {
    for tool in [MarkTool::Rectangle, MarkTool::Ellipse] {
        for fill in [MarkFill::None, MarkFill::Tinted, MarkFill::Solid] {
            let mut document = MarkDocument::new();
            let style = MarkStyle { fill, ..mark_style(tool) };
            let id = draw_in(&mut document, tool, style, point(100.0, 100.0), point(200.0, 160.0));
            document.select(None);
            let inside = if fill == MarkFill::None { None } else { body(id) };
            for (x, expected) in [(92.5, None), (95.5, body(id)), (104.5, body(id)), (150.0, inside)] {
                assert_eq!(document.hit(point(x, 130.0), 5.0), expected, "{tool:?} {fill:?} at {x}");
            }
        }
    }
}

#[test]
fn everything_else_is_hit_inside_and_a_little_outside() {
    let from = point(100.0, 100.0);
    // Where each is drawn to, and two points below it. The second one is too far away.
    for (tool, to, near, far) in [
        (MarkTool::Arrow, point(200.0, 100.0), point(150.0, 106.0), point(150.0, 108.0)),
        (MarkTool::Pen, point(200.0, 100.0), point(150.0, 106.5), point(150.0, 107.5)),
        (MarkTool::Highlighter, point(200.0, 100.0), point(150.0, 114.5), point(150.0, 115.5)),
        (MarkTool::Text, from, point(130.0, 116.5), point(130.0, 117.5)),
        (MarkTool::Counter, from, point(100.0, 121.0), point(100.0, 122.0)),
        (MarkTool::Redaction, point(200.0, 140.0), point(150.0, 144.5), point(150.0, 145.5)),
        (MarkTool::Spotlight, point(200.0, 140.0), point(150.0, 144.5), point(150.0, 145.5)),
        (MarkTool::Magnifier, point(130.0, 100.0), point(100.0, 134.5), point(100.0, 135.5)),
        (MarkTool::Stamp, from, point(100.0, 124.5), point(100.0, 125.5)),
    ] {
        let mut document = MarkDocument::new();
        let id = draw(&mut document, tool, from, to);
        document.select(Some(id));
        let MarkArea { x, y, width, height } = selected(&document).area;
        let middle = point(x + width / 2.0, y + height / 2.0);
        document.select(None);
        for (at, reach, expected) in
            [(middle, 0.0, body(id)), (near, 5.0, body(id)), (near, 0.0, None), (far, 5.0, None)]
        {
            assert_eq!(document.hit(at, reach), expected, "{tool:?} at {at:?}");
        }
    }
}

#[test]
fn the_mark_on_top_is_hit_and_spotlights_come_last() {
    let (from, middle, to) = (point(100.0, 100.0), point(150.0, 130.0), point(200.0, 160.0));
    let mut document = MarkDocument::new();
    let solid = MarkStyle { fill: MarkFill::Solid, ..mark_style(MarkTool::Rectangle) };
    let rectangle = draw_in(&mut document, MarkTool::Rectangle, solid, from, to);
    let redaction = draw(&mut document, MarkTool::Redaction, from, to);
    let stamp = draw(&mut document, MarkTool::Stamp, middle, middle);
    let highlight = draw(&mut document, MarkTool::Highlighter, point(100.0, 130.0), point(200.0, 130.0));
    let spotlight = draw(&mut document, MarkTool::Spotlight, from, to);
    document.select(None);
    for id in [stamp, rectangle, highlight, redaction, spotlight] {
        assert_eq!(document.hit(middle, 0.0), body(id));
        document.delete(id);
    }
    assert_eq!(document.hit(middle, 1000.0), None);
}

#[test]
fn handles_of_the_selected_mark_come_first() {
    let mut document = MarkDocument::new();
    let below = draw(&mut document, MarkTool::Rectangle, point(100.0, 100.0), point(200.0, 160.0));
    let solid = MarkStyle { fill: MarkFill::Solid, ..mark_style(MarkTool::Rectangle) };
    let above = draw_in(&mut document, MarkTool::Rectangle, solid, point(190.0, 150.0), point(260.0, 220.0));
    let corner = point(203.0, 163.0);
    assert_eq!(document.hit(corner, 5.0), body(above));
    document.select(Some(below));
    assert_eq!(document.hit(corner, 5.0), handle(below, 4));
    assert_eq!(document.hit(corner, 4.0), body(above));
}

#[test]
fn a_small_mark_can_still_be_moved() {
    let mut document = MarkDocument::new();
    let id = draw(&mut document, MarkTool::Redaction, point(100.0, 100.0), point(112.0, 112.0));
    assert_eq!(document.hit(point(106.0, 106.0), 9.0), body(id));
    assert_eq!(document.hit(point(95.0, 95.0), 9.0), handle(id, 0));
    assert_eq!(document.hit(point(106.0, 118.0), 9.0), handle(id, 5));
}

#[test]
fn every_handle_of_a_box_moves_its_own_sides() {
    let cases = [
        (MarkDirection::TopLeft, area(110.0, 106.0, 190.0, 94.0)),
        (MarkDirection::Top, area(100.0, 106.0, 200.0, 94.0)),
        (MarkDirection::TopRight, area(100.0, 106.0, 210.0, 94.0)),
        (MarkDirection::Right, area(100.0, 100.0, 210.0, 100.0)),
        (MarkDirection::BottomRight, area(100.0, 100.0, 210.0, 106.0)),
        (MarkDirection::Bottom, area(100.0, 100.0, 200.0, 106.0)),
        (MarkDirection::BottomLeft, area(110.0, 100.0, 190.0, 106.0)),
        (MarkDirection::Left, area(110.0, 100.0, 190.0, 100.0)),
    ];
    for tool in [MarkTool::Rectangle, MarkTool::Ellipse, MarkTool::Redaction, MarkTool::Spotlight] {
        let mut document = MarkDocument::new();
        draw(&mut document, tool, point(100.0, 100.0), point(300.0, 200.0));
        let handles = selected(&document).handles;
        assert_eq!(handles.len(), cases.len());
        for (handle, (direction, expected)) in handles.into_iter().zip(cases) {
            assert_eq!(handle.direction, direction);
            // The pointer does not hit the handle exactly, which must not make it jump.
            let MarkPoint { x, y } = handle.position;
            let part = MarkPart::Handle { index: handle.index };
            pull(&mut document, part, point(x + 3.0, y - 2.0), point(x + 13.0, y + 4.0), FREE);
            assert_eq!(selected(&document).area, expected, "{tool:?} {direction:?}");
            assert!(document.undo());
            assert_eq!(selected(&document).area, area(100.0, 100.0, 200.0, 100.0));
        }
    }
}

#[test]
fn a_handle_may_go_over_the_other_side_and_come_back() {
    let mut document = MarkDocument::new();
    draw(&mut document, MarkTool::Redaction, point(100.0, 100.0), point(200.0, 160.0));
    document.grab(MarkPart::Handle { index: 4 }, point(200.0, 160.0));
    for (to, modifiers, expected) in [
        (point(60.0, 70.0), FREE, area(60.0, 70.0, 40.0, 30.0)),
        (point(100.0, 100.0), FREE, area(100.0, 100.0, 4.0, 4.0)),
        (point(300.0, 170.0), PROPORTIONAL, area(100.0, 100.0, 200.0, 120.0)),
        (point(180.0, 150.0), FROM_CENTER, area(120.0, 110.0, 60.0, 40.0)),
        (point(200.0, 160.0), FREE, area(100.0, 100.0, 100.0, 60.0)),
    ] {
        document.drag(to, modifiers);
        assert_eq!(selected(&document).area, expected);
    }
    document.finish();
    assert!(document.undo() && document.is_empty(), "in the end nothing has changed");
}

#[test]
fn a_corner_of_a_text_changes_its_size() {
    let mut document = MarkDocument::new();
    let id = draw(&mut document, MarkTool::Text, point(100.0, 100.0), point(100.0, 100.0));
    let seen = |document: &MarkDocument| (selected(document).style.size, selected(document).area);
    assert_eq!(seen(&document), (20.0, area(100.0, 88.0, 60.0, 24.0)));
    pull_handle(&mut document, 2, point(220.0, 136.0), FREE);
    assert_eq!(seen(&document), (40.0, area(100.0, 88.0, 120.0, 48.0)));

    // How large it is exactly, only the platform knows.
    document.measure(id, 118.0, 47.0);
    assert_eq!(seen(&document), (40.0, area(100.0, 88.0, 118.0, 47.0)));
    assert!(document.undo());
    assert_eq!(seen(&document), (20.0, area(100.0, 88.0, 60.0, 24.0)));
    assert!(document.redo());
    assert_eq!(seen(&document), (40.0, area(100.0, 88.0, 118.0, 47.0)));
}

#[test]
fn what_is_still_being_typed_is_no_part_of_the_document() {
    let mut document = MarkDocument::new();
    let id = draw(&mut document, MarkTool::Text, point(100.0, 100.0), point(100.0, 100.0));
    let hello = area(100.0, 88.0, 60.0, 24.0);
    document.measure(id, 200.0, 24.0);
    assert_eq!(selected(&document).area, area(100.0, 88.0, 200.0, 24.0));

    let mut read = MarkDocument::from_json(&document.to_json()).unwrap();
    read.select(Some(id));
    assert_eq!(selected(&read).area, hello);

    document.set_text(id, "Hello there", 130.0, 24.0);
    assert_eq!(selected(&document).area, area(100.0, 88.0, 130.0, 24.0));
    assert!(document.undo());
    assert_eq!((document.text(id).as_deref(), selected(&document).area), (Some("Hello"), hello));
}

#[test]
fn handles_change_the_size_of_stamps_counters_and_magnifiers() {
    let center = point(100.0, 100.0);
    let mut document = MarkDocument::new();
    draw(&mut document, MarkTool::Stamp, center, center);
    pull_handle(&mut document, 0, point(60.0, 60.0), FREE);
    let MarkSelection { style, area: place, .. } = selected(&document);
    assert_eq!((style.size, place), (60.0, area(60.0, 60.0, 60.0, 60.0)));
    pull_handle(&mut document, 0, point(70.0, 70.0), FROM_CENTER);
    assert_eq!(selected(&document).area, area(70.0, 70.0, 40.0, 40.0));

    draw(&mut document, MarkTool::Counter, center, center);
    let MarkSelection { area: before, handles, .. } = selected(&document);
    assert_eq!((handles.len(), handles[0].direction), (1, MarkDirection::BottomRight));
    pull_handle(&mut document, 0, point(123.36, 123.36), FREE);
    let MarkSelection { style, area: after, .. } = selected(&document);
    assert!((style.size - 56.0).abs() < 0.05, "{}", style.size);
    assert!((after.x + after.width / 2.0 - 100.0).abs() < 0.01 && after.width > 1.9 * before.width, "{after:?}");

    draw(&mut document, MarkTool::Magnifier, center, point(130.0, 100.0));
    let MarkSelection { area: place, handles, .. } = selected(&document);
    assert_eq!((place, handles.len()), (area(70.0, 70.0, 60.0, 60.0), 1));
    assert_eq!((handles[0].position, handles[0].direction), (point(130.0, 100.0), MarkDirection::Right));
    pull_handle(&mut document, 0, point(150.0, 100.0), FREE);
    assert_eq!(selected(&document).area, area(50.0, 50.0, 100.0, 100.0));
}

#[test]
fn an_arrow_bends_where_its_middle_is_pulled_to() {
    let mut document = MarkDocument::new();
    draw(&mut document, MarkTool::Arrow, point(100.0, 100.0), point(200.0, 100.0));
    let positions = |document: &MarkDocument| -> Vec<MarkPoint> {
        selected(document).handles.iter().map(|handle| handle.position).collect()
    };
    pull_handle(&mut document, 2, point(150.0, 60.0), FREE);
    assert_eq!(selected(&document).style.line, MarkLine::Bent);
    assert_eq!(positions(&document), [point(100.0, 100.0), point(200.0, 100.0), point(150.0, 60.0)]);
    pull_handle(&mut document, 1, point(300.0, 100.0), FREE);
    assert_eq!(positions(&document), [point(100.0, 100.0), point(300.0, 100.0), point(200.0, 20.0)]);

    let style = selected(&document).style;
    document.restyle(MarkStyle { line: MarkLine::Plain, ..style });
    assert_eq!(positions(&document), [point(100.0, 100.0), point(300.0, 100.0)]);
}

#[test]
fn every_mark_moves_as_a_whole() {
    for tool in TOOLS {
        let mut document = MarkDocument::new();
        let id = draw(&mut document, tool, point(100.0, 100.0), point(180.0, 150.0));
        document.select(Some(id));
        let (seen, before) = (look(&mut document), selected(&document));
        for (to, modifiers, dx, dy) in [
            (point(150.0, 92.0), FREE, 30.0, -18.0),
            (point(150.0, 92.0), PROPORTIONAL, 30.0, 0.0),
            (point(128.0, 80.5), PROPORTIONAL, 0.0, -29.5),
        ] {
            pull(&mut document, MarkPart::Body, point(120.0, 110.0), to, modifiers);
            let after = selected(&document);
            let expected = MarkArea { x: snap(before.area.x + dx), y: snap(before.area.y + dy), ..before.area };
            assert_eq!((after.area, &after.style), (expected, &before.style), "{tool:?}");
            assert!(document.undo());
        }
        assert_eq!(look(&mut document), seen);
    }
}

#[test]
fn a_duplicate_lies_next_to_its_original() {
    let mut document = everything();
    let mut last = 11;
    for id in ids(&document) {
        document.select(Some(id));
        let original = selected(&document);
        let copy = document.duplicate(id).unwrap();
        assert!(copy > last, "no identifier is used twice");
        last = copy;

        let duplicate = selected(&document);
        assert_eq!((duplicate.id, duplicate.tool, &duplicate.style), (copy, original.tool, &original.style));
        let (x, y) = (snap(original.area.x + 12.0), snap(original.area.y + 12.0));
        assert_eq!(duplicate.area, MarkArea { x, y, ..original.area });
        assert!(document.undo());
    }
    assert_eq!((document.duplicate(0), document.duplicate(last)), (None, None));
}

#[test]
fn no_two_redactions_look_alike() {
    let seeds = |document: &MarkDocument| -> Vec<u64> {
        let commands = document.marks().into_iter().flat_map(|picture| picture.commands);
        commands
            .filter_map(|command| if let MarkCommand::Redact { seed, .. } = command { Some(seed) } else { None })
            .collect()
    };
    let mut document = MarkDocument::new();
    let first = draw(&mut document, MarkTool::Redaction, point(10.0, 10.0), point(60.0, 30.0));
    draw(&mut document, MarkTool::Redaction, point(10.0, 10.0), point(60.0, 30.0));
    document.duplicate(first);
    let before = seeds(&document);
    assert!(before.len() == 3 && before[0] != before[1] && before[1] != before[2] && before[2] != before[0]);

    document.nudge(5.0, 5.0);
    document.restyle(MarkStyle { strength: 0.9, ..mark_style(MarkTool::Redaction) });
    document.clear();
    document.undo();
    assert_eq!(seeds(&document), before, "a redaction never changes its pattern");
}

#[test]
fn what_is_deleted_comes_back_selected() {
    let mut document = MarkDocument::new();
    let [first, second] = [10.0, 60.0].map(|x| draw(&mut document, MarkTool::Stamp, point(x, 50.0), point(x, 50.0)));
    let seen = look(&mut document);
    document.delete(second);
    assert!(document.selection().is_none() && ids(&document) == [first]);
    assert!(document.undo());
    assert_eq!((selected(&document).id, look(&mut document) == seen), (second, true));

    document.clear();
    assert!(document.is_empty() && document.marks().is_empty() && document.selection().is_none());
    assert!(document.undo());
    assert_eq!((selected(&document).id, look(&mut document) == seen), (second, true));
}

#[test]
fn absurd_numbers_do_no_harm() {
    const ABSURD: [f64; 6] = [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, f64::MAX, f64::MIN, 1e-300];
    for (tool, one) in TOOLS.into_iter().flat_map(|tool| ABSURD.map(|number| (tool, number))) {
        for other in ABSURD {
            let mut document = MarkDocument::for_picture(one, other);
            let (here, there) = (point(one, other), point(other, one));
            let style = MarkStyle {
                color: u32::MAX,
                width: one,
                size: other,
                corner_radius: one,
                strength: other,
                zoom: one,
                stamp: String::new(),
                number: u32::MAX,
                ..mark_style(tool)
            };
            document.begin(tool, style.clone(), here);
            document.drag(there, FROM_CENTER);
            document.finish();

            let id = draw(&mut document, tool, point(10.0, 10.0), point(90.0, 80.0));
            for (index, modifiers) in [(0, FREE), (1, PROPORTIONAL), (2, FROM_CENTER), (7, FREE), (u32::MAX, FREE)] {
                document.select(Some(id));
                pull(&mut document, MarkPart::Handle { index }, point(10.0, 10.0), there, modifiers);
                pull(&mut document, MarkPart::Body, here, there, modifiers);
            }
            document.restyle(style);
            document.nudge(one, other);
            document.set_text(id, "Hello", one, other);
            document.measure(id, other, one);
            document.hit(here, other);
            document.crop(area(one, other, other, one));
            document.rotate();
            document.flip();
            for nobody in [0, u64::MAX] {
                document.select(Some(nobody));
                document.set_text(nobody, "Hello", 1.0, 1.0);
                document.measure(nobody, 1.0, 1.0);
                document.delete(nobody);
                assert!(document.duplicate(nobody).is_none() && document.text(nobody).is_none());
            }
            assert!(document.duplicate(id).is_some());

            assert_finite(&mut document);
            assert_finite(&mut document.placed(one, other, other, one));
            assert_finite(&mut MarkDocument::from_json(&document.to_json()).unwrap());
        }
    }
}
