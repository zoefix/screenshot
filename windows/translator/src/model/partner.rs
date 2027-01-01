//! Somebody who can be asked for translations.

use screenshot_translate::{Answer as Reply, Block, Item, Job};
use screenshot_translation::{ModelProblem, ModelWish};

use crate::stop::Stop;

/// Takes translations as they come, in any order and from any thread.
pub type Take<'a> = &'a (dyn Fn(Vec<Item>) + Sync);

pub trait Partner: Send + Sync {
    /// So many requests go on at the same time.
    fn most_requests(&self) -> usize;

    /// Reads what comes back.
    fn reply(&self, blocks: &[Block]) -> Reply;

    /// Sends a request, and hands on the translations as they come. `without` is what the model does not accept.
    /// Returns when nothing more is needed or nothing more comes.
    fn ask(
        &self,
        job: &Job,
        without: &[ModelWish],
        reply: &mut Reply,
        stop: &Stop,
        take: Take<'_>,
    ) -> Result<(), Refusal>;
}

/// Why there is no answer that could be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refusal {
    /// Of HTTP. 0 when there was no answer at all.
    pub status: u16,
    pub problem: ModelProblem,
    /// What there was in the request that not every model accepts.
    pub wishes: Vec<ModelWish>,
    /// What the service did not like about the request, if it says so.
    pub complaint: Option<ModelWish>,
    /// Somebody was there, but the connection broke. That happens when one was kept open for too long, and hardly ever
    /// twice.
    pub is_broken: bool,
}

impl From<ModelProblem> for Refusal {
    fn from(problem: ModelProblem) -> Self {
        Self { status: 0, problem, wishes: Vec::new(), complaint: None, is_broken: false }
    }
}

impl Refusal {
    /// The request was wrong for this model, and not the key, the account or the texts.
    pub fn is_about_the_request(&self) -> bool {
        let is_open = matches!(self.problem, ModelProblem::Other { .. } | ModelProblem::TooLarge);
        is_open && [400, 413, 422].contains(&self.status)
    }
}
