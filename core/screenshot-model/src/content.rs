//! What a document consists of at a time: the marks and the frame.

use std::collections::{BTreeMap, btree_map::Entry};
use std::mem;
use std::sync::atomic::{AtomicU64, Ordering};

use kurbo::{Point, Vec2};

use crate::frame::MarkFrame;
use crate::history::Step;
use crate::mark::Mark;
use crate::picture::{MarkPath, MarkPicture, MarkVeil};
use crate::style::MarkTool;

/// Nobody draws so many marks. More than that are a mistake or an attack.
pub(crate) const MAX_MARKS: usize = 10_000;

#[derive(Debug, Default)]
pub(crate) struct Content {
    pub frame: Option<MarkFrame>,
    /// By their identifiers. The younger a mark is, the higher is its identifier.
    marks: BTreeMap<u64, Shown>,
    /// The highest identifier that was ever in use.
    last_id: u64,
    /// The veil as it was the last time somebody asked for it.
    veil: Option<MarkVeil>,
}

/// A mark, and the revision of its picture.
#[derive(Debug)]
struct Shown {
    mark: Mark,
    revision: u64,
}

impl Shown {
    fn new(mark: Mark) -> Self {
        Self { mark, revision: new_revision() }
    }

    fn replace(&mut self, mark: Mark) -> Mark {
        if mark != self.mark && mark.commands() != self.mark.commands() {
            self.revision = new_revision();
        }
        mem::replace(&mut self.mark, mark)
    }
}

/// No number is ever given out twice, not even to different documents, so nobody can take one picture for another.
fn new_revision() -> u64 {
    static LAST: AtomicU64 = AtomicU64::new(0);
    LAST.fetch_add(1, Ordering::Relaxed) + 1
}

impl Content {
    pub(crate) fn framed(frame: MarkFrame) -> Self {
        Self { frame: Some(frame), ..Self::default() }
    }

    /// The same marks at some distance in another frame.
    pub(crate) fn placed(&self, by: Vec2, frame: MarkFrame) -> Self {
        let mut content = Self { last_id: self.last_id, ..Self::framed(frame) };
        for (id, mark) in self.marks() {
            content.put(id, Some(mark.clone().settled().moved(by)));
        }
        content
    }

    /// All marks, the oldest first. A text without characters does not count yet.
    pub(crate) fn marks(&self) -> impl Iterator<Item = (u64, &Mark)> {
        self.marks.iter().map(|(&id, shown)| (id, &shown.mark)).filter(|(_, mark)| !mark.is_unwritten())
    }

    pub(crate) fn mark(&self, id: u64) -> Option<&Mark> {
        self.marks.get(&id).map(|shown| &shown.mark)
    }

    /// Whether there can be no other mark, for want of room or of identifiers.
    pub(crate) fn is_full(&self) -> bool {
        self.marks.len() >= MAX_MARKS || self.last_id == u64::MAX
    }

    /// Only as long as the content is not full.
    pub(crate) fn new_id(&mut self) -> u64 {
        self.last_id += 1;
        self.last_id
    }

    /// One more than the highest counter.
    pub(crate) fn next_number(&self) -> u32 {
        let counters = self.marks().filter(|(_, mark)| mark.tool == MarkTool::Counter);
        counters.map(|(_, mark)| mark.style.number).max().unwrap_or(0) + 1
    }

    /// Puts a mark in the place of the one with the same identifier, or takes that one away. Returns it.
    pub(crate) fn put(&mut self, id: u64, mark: Option<Mark>) -> Option<Mark> {
        match (self.marks.entry(id), mark) {
            (Entry::Occupied(mut entry), Some(mark)) => Some(entry.get_mut().replace(mark)),
            (Entry::Occupied(entry), None) => Some(entry.remove().mark),
            (Entry::Vacant(entry), Some(mark)) => {
                entry.insert(Shown::new(mark));
                self.last_id = self.last_id.max(id);
                None
            }
            (Entry::Vacant(_), None) => None,
        }
    }

    /// Takes all marks away. Returns those that count.
    pub(crate) fn clear(&mut self) -> Vec<(u64, Option<Mark>)> {
        let marks = mem::take(&mut self.marks).into_iter().map(|(id, shown)| (id, shown.mark.settled()));
        marks.filter(|(_, mark)| !mark.is_unwritten()).map(|(id, mark)| (id, Some(mark))).collect()
    }

    /// Takes away texts that nobody has written.
    pub(crate) fn tidy(&mut self) {
        self.marks.retain(|_, shown| !shown.mark.is_unwritten());
    }

    /// Goes to the other side of a change. Returns the way back.
    pub(crate) fn apply(&mut self, step: Step) -> Step {
        match step {
            Step::Marks(marks) => {
                let other = marks.into_iter().map(|(id, mark)| (id, self.put(id, mark).map(Mark::settled)));
                Step::Marks(other.collect())
            }
            Step::Frame { frame, motion } => {
                let before = self.frame.replace(frame).unwrap_or(frame);
                if let Some(motion) = motion {
                    let canvas = before.canvas();
                    self.map(|point| motion.moved(point, canvas));
                }
                Step::Frame { frame: before, motion: motion.map(|motion| motion.inverse()) }
            }
        }
    }

    fn map(&mut self, map: impl Fn(Point) -> Point) {
        for shown in self.marks.values_mut() {
            let mark = shown.mark.mapped(&map);
            shown.replace(mark);
        }
    }

    /// Everything there is to paint, in this order.
    pub(crate) fn pictures(&self) -> Vec<MarkPicture> {
        let picture = |(&id, Shown { mark, revision }): (&u64, &Shown)| {
            MarkPicture::new(id, *revision, mark.level(), mark.commands())
        };
        let mut pictures: Vec<MarkPicture> = self.marks.iter().filter_map(picture).collect();
        pictures.sort_by_key(|picture| picture.level);
        pictures
    }

    /// The darkness around all spotlights. The darkest of them decides.
    pub(crate) fn veil(&mut self) -> Option<MarkVeil> {
        let (mut opacity, mut holes): (f64, MarkPath) = Default::default();
        for (hole, mark) in self.marks.values().filter_map(|Shown { mark, .. }| Some((mark.hole()?, mark))) {
            opacity = opacity.max(mark.style.strength);
            holes.steps.extend(hole.steps);
        }
        let before = self.veil.take();
        if holes.steps.is_empty() {
            return None;
        }
        let same = before.filter(|veil| veil.opacity == opacity && veil.holes == holes);
        self.veil = Some(same.unwrap_or_else(|| MarkVeil { revision: new_revision(), opacity, holes }));
        self.veil.clone()
    }

    /// The mark on top at a point. Spotlights come last, because everything in them is above them.
    pub(crate) fn topmost(&self, at: Point, reach: f64) -> Option<u64> {
        let near = self.marks.iter().filter(|(_, shown)| shown.mark.is_hit(at, reach));
        let rank = |(id, Shown { mark, .. }): &(&u64, &Shown)| (mark.tool != MarkTool::Spotlight, mark.level(), **id);
        near.max_by_key(rank).map(|(&id, _)| id)
    }
}
