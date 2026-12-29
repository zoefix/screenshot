use std::collections::{HashMap, VecDeque};
use std::iter;

use super::*;
use crate::picture::{MarkCommand, MarkPath};
use crate::style::{MarkAlignment, MarkFill, MarkLine, MarkRedaction};

/// Returns how many steps there were.
fn undo_all(document: &mut MarkDocument) -> usize {
    iter::from_fn(|| document.undo().then_some(())).count()
}

#[test]
fn styles_and_nudges_join_the_step_before() {
    let mut document = MarkDocument::new();
    draw(&mut document, MarkTool::Rectangle, point(10.0, 10.0), point(60.0, 60.0));
    let drawn = look(&mut document);
    let paint = |document: &mut MarkDocument, color: u32| {
        document.restyle(MarkStyle { color, ..mark_style(MarkTool::Rectangle) });
    };
    (1..=5).for_each(|color| paint(&mut document, color));
    let painted = look(&mut document);
    (0..5).for_each(|_| document.nudge(1.0, -1.0));
    let nudged = look(&mut document);
    paint(&mut document, 6);
    for expected in [nudged, painted, drawn] {
        assert!(document.undo());
        assert_eq!(look(&mut document), expected);
    }
}

#[test]
fn another_selection_and_going_back_begin_a_new_step() {
    let mut document = MarkDocument::new();
    let marks = [10.0, 60.0].map(|x| draw(&mut document, MarkTool::Stamp, point(x, 50.0), point(x, 50.0)));
    for index in [0, 0, 1, 1, 0] {
        document.select(Some(marks[index]));
        document.nudge(1.0, 0.0);
    }
    assert_eq!(undo_all(&mut document), 2 + 3);

    assert!(document.redo());
    document.nudge(1.0, 0.0);
    assert_eq!(undo_all(&mut document), 1 + 1);
}

#[test]
fn a_text_counts_from_its_first_characters_on() {
    let begin = |document: &mut MarkDocument| {
        document.begin(MarkTool::Text, mark_style(MarkTool::Text), point(50.0, 50.0));
        document.finish().unwrap()
    };
    let mut document = MarkDocument::new();
    let id = begin(&mut document);
    assert_eq!((document.text(id).as_deref(), document.marks().len()), (Some(""), 1), "there is something to type on");
    assert!(document.is_empty() && !document.can_undo() && document.duplicate(id).is_none());
    document.measure(id, 5.0, 24.0);
    document.nudge(1.0, 1.0);
    document.set_text(id, " \n ", 10.0, 48.0);
    assert!(document.marks().is_empty() && document.text(id).is_none() && !document.can_undo());

    let id = begin(&mut document);
    document.set_text(id, "Hi", 20.0, 24.0);
    document.set_text(id, "Hi", 21.0, 25.0);
    assert!(document.undo() && document.marks().is_empty() && !document.can_undo(), "one step for all of it");
    assert!(document.redo());
    document.set_text(id, "Hi there", 80.0, 24.0);
    document.set_text(id, "", 0.0, 0.0);
    assert!(document.is_empty());
    for expected in ["Hi there", "Hi"] {
        assert!(document.undo());
        assert_eq!(document.text(id).as_deref(), Some(expected));
    }

    let forgotten = begin(&mut document);
    draw(&mut document, MarkTool::Arrow, point(10.0, 10.0), point(90.0, 90.0));
    assert_eq!((document.text(forgotten), document.marks().len()), (None, 2));
}

#[test]
fn what_changes_nothing_is_no_step() {
    let mut document = everything();
    document.nudge(1.0, 1.0);
    document.undo();
    let seen = look(&mut document);
    for id in ids(&document) {
        document.select(Some(id));
        document.grab(MarkPart::Body, point(0.0, 0.0));
        document.drag(point(30.0, 30.0), FREE);
        document.drag(point(0.0, 0.0), FREE);
        document.finish();
        document.grab(MarkPart::Handle { index: 0 }, point(0.0, 0.0));
        document.drag(point(30.0, 40.0), FREE);
        document.cancel();
        let style = document.selection().unwrap().style;
        document.restyle(style);
        document.nudge(0.001, 0.0);
        document.set_text(id, "Hello", 60.0, 24.0);
        assert!(document.can_redo(), "a step would have made that impossible, with mark {id}");
    }
    document.crop(document.frame().unwrap().crop);
    document.delete(99);
    document.select(None);
    document.nudge(5.0, 5.0);
    document.restyle(mark_style(MarkTool::Pen));
    assert!(document.can_redo());
    assert_eq!(look(&mut document), seen);
}

#[test]
fn only_200_steps_are_remembered() {
    let mut document = MarkDocument::new();
    for _ in 0..250 {
        draw(&mut document, MarkTool::Stamp, point(50.0, 50.0), point(50.0, 50.0));
    }
    assert_eq!((undo_all(&mut document), document.marks().len()), (200, 50));
    assert_eq!((iter::from_fn(|| document.redo().then_some(())).count(), document.marks().len()), (200, 250));
}

#[test]
fn only_what_has_changed_gets_another_revision() {
    let mut document = everything();
    let revisions = |document: &MarkDocument| -> Vec<(u64, u64)> {
        document.marks().iter().map(|picture| (picture.id, picture.revision)).collect()
    };
    let before = revisions(&document);
    document.select(Some(2));
    document.hit(point(50.0, 125.0), 9.0);
    document.crop(area(0.0, 0.0, 300.0, 300.0));
    document.to_json();
    assert_eq!(revisions(&document), before);

    document.nudge(1.0, 0.0);
    let after = revisions(&document);
    document.undo();
    let again = revisions(&document);
    for ((before, after), again) in before.into_iter().zip(after).zip(again) {
        if before.0 == 2 {
            assert!(before.1 < after.1 && after.1 < again.1, "a number that was used once is never used again");
        } else {
            assert!(before == after && after == again);
        }
    }
}

/// Numbers without a pattern, the same ones every time.
struct Dice(u32);

impl Dice {
    fn roll(&mut self, sides: u32) -> u32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 12) % sides
    }

    fn pick<T: Copy>(&mut self, choices: &[T]) -> T {
        choices[self.roll(choices.len() as u32) as usize]
    }

    fn length(&mut self, limit: u32) -> f64 {
        f64::from(self.roll(4 * limit)) / 4.0
    }

    fn point(&mut self) -> MarkPoint {
        point(self.length(400), self.length(250))
    }

    fn modifiers(&mut self) -> MarkModifiers {
        MarkModifiers { proportional: self.roll(4) == 0, from_center: self.roll(4) == 0 }
    }

    fn style(&mut self) -> MarkStyle {
        MarkStyle {
            color: self.pick(&[0xFF453A, 0x0A84FF, 0xFFD60A]),
            width: self.pick(&[2.0, 4.0, 10.0]),
            size: self.pick(&[15.0, 28.0, 64.0]),
            line: self.pick(&[MarkLine::Arrow, MarkLine::Bent, MarkLine::Plain]),
            fill: self.pick(&[MarkFill::None, MarkFill::Tinted, MarkFill::Solid]),
            corner_radius: self.pick(&[0.0, 8.0]),
            has_background: self.roll(2) == 0,
            alignment: self.pick(&[MarkAlignment::Leading, MarkAlignment::Center, MarkAlignment::Trailing]),
            redaction: self.pick(&[MarkRedaction::Pixelate, MarkRedaction::Blur, MarkRedaction::Solid]),
            strength: self.pick(&[0.2, 0.5, 0.9]),
            zoom: self.pick(&[1.5, 2.0, 4.0]),
            stamp: self.pick(&["👍", "🐛"]).to_owned(),
            number: 0,
        }
    }
}

/// Everything that history has to bring back.
#[derive(Debug, PartialEq)]
struct State {
    frame: Option<MarkFrame>,
    marks: Vec<(u64, Mark)>,
}

impl State {
    fn of(document: &MarkDocument) -> Self {
        let marks = document.content.marks().map(|(id, mark)| (id, mark.clone())).collect();
        Self { frame: document.frame(), marks }
    }

    fn pictures(&self) -> Vec<(u64, Vec<MarkCommand>, Option<MarkPath>)> {
        self.marks.iter().map(|(id, mark)| (*id, mark.commands(), mark.hole())).collect()
    }
}

/// A document next to a history that simply keeps every state as a whole.
struct Replay {
    document: MarkDocument,
    past: VecDeque<State>,
    future: Vec<State>,
    /// What would join the last step.
    open: Option<Repeat>,
}

impl Replay {
    fn new() -> Self {
        let document = MarkDocument::for_picture(400.0, 250.0);
        Self { document, past: VecDeque::new(), future: Vec::new(), open: None }
    }

    /// Does something that is one step if it changes anything.
    fn act(&mut self, repeat: Option<Repeat>, action: impl FnOnce(&mut MarkDocument)) {
        let before = State::of(&self.document);
        action(&mut self.document);
        if State::of(&self.document) == before {
            return;
        }
        if repeat.is_none() || repeat != self.open {
            self.past.push_back(before);
        }
        if self.past.len() > 200 {
            self.past.pop_front();
        }
        self.future.clear();
        self.open = repeat;
    }

    fn select(&mut self, id: Option<u64>) {
        let before = self.document.selected;
        self.document.select(id);
        if self.document.selected != before {
            self.open = None;
        }
    }

    fn undo(&mut self) {
        let before = State::of(&self.document);
        let expected = self.past.pop_back();
        assert_eq!(self.document.undo(), expected.is_some());
        if let Some(expected) = expected {
            assert_eq!(State::of(&self.document), expected);
            self.future.push(before);
        }
        self.open = None;
    }

    fn redo(&mut self) {
        let before = State::of(&self.document);
        let expected = self.future.pop();
        assert_eq!(self.document.redo(), expected.is_some());
        if let Some(expected) = expected {
            assert_eq!(State::of(&self.document), expected);
            self.past.push_back(before);
        }
        self.open = None;
    }

    /// Does whatever the dice say.
    fn play(&mut self, dice: &mut Dice) {
        let marks = ids(&self.document);
        let id = if marks.is_empty() { 0 } else { dice.pick(&marks) };
        let (tool, from, to, modifiers) = (dice.pick(&TOOLS), dice.point(), dice.point(), dice.modifiers());
        match dice.roll(30) {
            0..=5 => {
                let style = dice.style();
                self.act(None, |document| {
                    document.begin(tool, style, from);
                    document.drag(to, modifiers);
                    if let Some(id) = document.finish() {
                        document.set_text(id, "Text", 50.0, 24.0);
                    }
                });
            }
            6..=9 => {
                self.select(Some(id));
                let index = dice.roll(9);
                let part = if index == 8 { MarkPart::Body } else { MarkPart::Handle { index } };
                let is_finished = dice.roll(4) > 0;
                self.act(None, |document| {
                    document.grab(part, from);
                    document.drag(to, modifiers);
                    if is_finished {
                        document.finish();
                    } else {
                        document.cancel();
                    }
                });
            }
            10 | 11 => {
                let style = dice.style();
                self.act(Some(Repeat::Restyle), |document| document.restyle(style));
            }
            12..=14 => {
                for _ in 0..=dice.roll(3) {
                    let (dx, dy) = (dice.length(3) - 1.0, dice.length(3) - 1.0);
                    self.act(Some(Repeat::Nudge), |document| document.nudge(dx, dy));
                }
            }
            15 => self.select((dice.roll(2) == 0).then_some(id)),
            16 => self.act(None, |document| {
                document.duplicate(id);
            }),
            17 => self.act(None, |document| document.delete(id)),
            18 => {
                // Never the same text twice, because that would only correct its size.
                let text = if dice.roll(4) == 0 { String::new() } else { format!("Text {}", dice.0) };
                self.act(None, |document| document.set_text(id, &text, 70.0, 24.0));
            }
            // Somebody opens a text and does something else before typing.
            19 => self.act(None, |document| {
                document.begin(MarkTool::Text, mark_style(MarkTool::Text), from);
                document.finish();
            }),
            20 => self.act(None, MarkDocument::rotate),
            21 => self.act(None, MarkDocument::flip),
            22 => {
                let crop = area(f64::from(dice.roll(300)), f64::from(dice.roll(300)), 90.0, 60.0);
                self.act(None, |document| document.crop(crop));
            }
            23 => self.act(None, MarkDocument::clear),
            24..=27 => self.undo(),
            _ => self.redo(),
        }
    }
}

#[test]
fn every_state_of_a_long_random_sequence_comes_back() {
    for seed in 0..4 {
        let (mut dice, mut replay) = (Dice(seed), Replay::new());
        let mut painted: HashMap<u64, (u64, Vec<MarkCommand>)> = HashMap::new();
        for turn in 0_u32..600 {
            replay.play(&mut dice);
            for MarkPicture { id, revision, commands, .. } in replay.document.marks() {
                let known = painted.entry(revision).or_insert_with(|| (id, commands.clone()));
                assert_eq!(*known, (id, commands), "revision {revision} has two pictures");
            }
            if turn.is_multiple_of(20) {
                let read = MarkDocument::from_json(&replay.document.to_json()).unwrap();
                let (read, state) = (State::of(&read), State::of(&replay.document));
                assert_eq!((read.frame, read.pictures()), (state.frame, state.pictures()));
            }
        }
        while !replay.past.is_empty() {
            replay.undo();
        }
        replay.undo();
        while !replay.future.is_empty() {
            replay.redo();
        }
        replay.redo();
    }
}
