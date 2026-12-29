use super::*;

#[test]
fn a_document_has_a_frame_only_for_a_picture() {
    let mut document = MarkDocument::new();
    draw(&mut document, MarkTool::Arrow, point(10.0, 10.0), point(90.0, 60.0));
    let seen = look(&mut document);
    document.rotate();
    document.flip();
    document.crop(area(0.0, 0.0, 50.0, 50.0));
    assert_eq!((look(&mut document), document.frame()), (seen, None));
    assert!(document.undo() && !document.can_undo());

    let frame = MarkDocument::for_picture(400.0, 250.0).frame().unwrap();
    let whole = area(0.0, 0.0, 400.0, 250.0);
    assert_eq!(frame, MarkFrame { width: 400.0, height: 250.0, turns: 0, flipped: false, crop: whole });
}

#[test]
fn marks_go_along_with_the_picture() {
    let mut document = MarkDocument::for_picture(400.0, 250.0);
    // Where each one is at first, after a quarter to the right, and after flipping that.
    let cases = [
        (
            MarkTool::Rectangle,
            [area(10.0, 20.0, 100.0, 60.0), area(170.0, 10.0, 60.0, 100.0), area(20.0, 10.0, 60.0, 100.0)],
        ),
        (
            MarkTool::Text,
            [area(110.0, 68.0, 60.0, 24.0), area(140.0, 128.0, 60.0, 24.0), area(50.0, 128.0, 60.0, 24.0)],
        ),
        (MarkTool::Stamp, [area(90.0, 60.0, 40.0, 40.0), area(150.0, 90.0, 40.0, 40.0), area(60.0, 90.0, 40.0, 40.0)]),
    ];
    let marks = cases.map(|(tool, _)| draw(&mut document, tool, point(10.0, 20.0), point(110.0, 80.0)));
    let places = |document: &mut MarkDocument| {
        marks.map(|id| {
            document.select(Some(id));
            document.selection().unwrap().area
        })
    };
    let seen = look(&mut document);
    assert_eq!(places(&mut document), cases.map(|(_, [place, ..])| place));

    document.rotate();
    assert_eq!(places(&mut document), cases.map(|(_, [_, place, _])| place));
    let turned =
        MarkFrame { width: 400.0, height: 250.0, turns: 1, flipped: false, crop: area(0.0, 0.0, 250.0, 400.0) };
    assert_eq!(document.frame(), Some(turned));

    document.flip();
    assert_eq!(places(&mut document), cases.map(|(_, [.., place])| place));
    assert_eq!(document.frame(), Some(MarkFrame { flipped: true, ..turned }));

    assert!(document.undo() && document.undo());
    assert_eq!(look(&mut document), seen);
}

#[test]
fn four_quarters_and_flipping_twice_lead_back() {
    let mut document = everything();
    let seen = look(&mut document);
    for _ in 0..4 {
        document.rotate();
    }
    assert_eq!(look(&mut document), seen);
    document.flip();
    assert_ne!(look(&mut document), seen);
    document.flip();
    assert_eq!(look(&mut document), seen);
    for _ in 0..6 {
        assert!(document.undo());
    }
    assert_eq!(look(&mut document), seen);
}

#[test]
fn cropping_moves_nothing_and_can_be_widened_again() {
    let mut document = everything();
    let seen = look(&mut document);
    let crop = |document: &MarkDocument| document.frame().unwrap().crop;
    document.crop(area(50.0, 40.0, 500.0, 200.0));
    assert_eq!(crop(&document), area(50.0, 40.0, 500.0, 200.0));
    document.crop(area(0.0, 0.0, 5000.0, 100.0));
    assert_eq!(crop(&document), area(0.0, 0.0, 1200.0, 100.0));
    for nonsense in [area(2000.0, 0.0, 10.0, 10.0), area(10.0, 10.0, 0.0, 0.0), area(f64::NAN, 0.0, 10.0, 10.0)] {
        document.crop(nonsense);
    }
    let Look { pictures, veil, .. } = look(&mut document);
    assert_eq!((&pictures, &veil), (&seen.pictures, &seen.veil));

    assert!(document.undo());
    assert_eq!(crop(&document), area(50.0, 40.0, 500.0, 200.0));
    assert!(document.undo());
    assert_eq!(look(&mut document), seen);
}

#[test]
fn a_placed_document_looks_the_same_somewhere_else() {
    let mut document = everything();
    let last = document.duplicate(7).unwrap();
    document.delete(last);
    document.begin(MarkTool::Text, mark_style(MarkTool::Text), point(50.0, 50.0));
    let unwritten = document.finish().unwrap();
    document.rotate();
    let (seen, marks) = (look(&mut document), ids(&document));

    let mut placed = document.placed(-30.0, 12.5, 500.0, 300.0);
    assert_eq!(look(&mut document), seen, "the original stays as it is");
    assert_eq!(placed.frame(), Some(MarkFrame::new(500.0, 300.0)));
    assert!(!placed.can_undo() && placed.selection().is_none() && placed.text(unwritten).is_none());
    assert_eq!(ids(&placed), marks);

    document.delete(unwritten);
    for id in marks {
        document.select(Some(id));
        document.nudge(-30.0, 12.5);
    }
    let (expected, actual) = (look(&mut document), look(&mut placed));
    assert_eq!((actual.pictures, actual.veil), (expected.pictures, expected.veil));

    // It goes on where the original was.
    let next = draw(&mut placed, MarkTool::Counter, point(50.0, 50.0), point(50.0, 50.0));
    assert!(next > unwritten && placed.selection().unwrap().style.number == 2);
    assert!(placed.undo() && !placed.can_undo());
}

#[test]
fn placing_somewhere_absurd_moves_nothing_too_far() {
    let mut document = everything();
    let seen = look(&mut document);
    let mut placed = document.placed(f64::NAN, 5.0, 1200.0, 300.0);
    assert_eq!(look(&mut placed), seen);
    for distance in [f64::MAX, f64::MIN, f64::INFINITY] {
        assert_finite(&mut document.placed(distance, distance, distance, distance));
    }
}
