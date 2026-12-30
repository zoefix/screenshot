//! What can be undone and redone.

use std::collections::VecDeque;

use crate::content::Content;
use crate::frame::{MarkFrame, Motion};
use crate::mark::Mark;

/// Older steps are forgotten.
const MAX_STEPS: usize = 200;

/// The way to the other side of a change. It has only what differs there, never the whole document.
#[derive(Debug)]
pub(crate) enum Step {
    /// How marks are there, by their identifiers. Some may not exist on that side.
    Marks(Vec<(u64, Option<Mark>)>),
    /// The frame there, and how everything moves on the way.
    Frame { frame: MarkFrame, motion: Option<Motion> },
}

/// Changes that join the step before if that was one of the same kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Repeat {
    Restyle,
    Nudge,
}

#[derive(Debug, Default)]
pub(crate) struct History {
    /// The ways back, the last one first to go, and the ways forward again.
    done: VecDeque<Step>,
    undone: Vec<Step>,
    /// What may still join the last step.
    open: Option<Repeat>,
}

impl History {
    /// Remembers the way back from a change. If the change joins the last step, that one leads back far enough.
    pub(crate) fn record(&mut self, back: Step, repeat: Option<Repeat>) {
        self.undone.clear();
        if repeat.is_none() || repeat != self.open {
            if self.done.len() == MAX_STEPS {
                self.done.pop_front();
            }
            self.done.push_back(back);
        }
        self.open = repeat;
    }

    /// Nothing joins the last step any more.
    pub(crate) fn close(&mut self) {
        self.open = None;
    }

    pub(crate) fn can_undo(&self) -> bool {
        !self.done.is_empty()
    }

    pub(crate) fn can_redo(&self) -> bool {
        !self.undone.is_empty()
    }

    pub(crate) fn undo(&mut self, content: &mut Content) -> bool {
        self.close();
        let Some(back) = self.done.pop_back() else { return false };
        self.undone.push(content.apply(back));
        true
    }

    pub(crate) fn redo(&mut self, content: &mut Content) -> bool {
        self.close();
        let Some(forward) = self.undone.pop() else { return false };
        self.done.push_back(content.apply(forward));
        true
    }
}
