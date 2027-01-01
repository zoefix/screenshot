//! What the user wants to have translated, and how often they want to ask for it.

use screenshot_translation::{ModelAccess, Origin, SecretPolicy, TranslateJob};

use super::{Decision, Translation, Worker};
use crate::translation::keys::wipe;
use crate::translation::plan::Plan;
use crate::translation::status::{Role, Status};

/// How much of the picture is asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Scope {
    /// All of it, except for what the user has written.
    Everything,
    /// All of it once more, although there is a translation already.
    Again,
    /// Only what nobody but this computer has translated yet. Nobody pays twice for what is there already.
    Rest,
}

/// The same without the key, which nobody may keep.
fn without_key(access: &ModelAccess) -> ModelAccess {
    ModelAccess {
        service: access.service.clone(),
        protocol: access.protocol,
        endpoint: access.endpoint.clone(),
        model: access.model.clone(),
        options: access.options.clone(),
        key: String::new(),
    }
}

impl Translation {
    /// Begins, or begins again with what the settings say by now. A picture is only read once.
    pub fn start(&mut self, worker: &mut impl Worker, plan: Plan) {
        self.run(worker, plan, Scope::Everything);
    }

    /// Another language for this picture.
    pub fn translate_into(&mut self, worker: &mut impl Worker, tag: &str, plan: Plan) {
        self.chosen = Some(tag.to_owned());
        self.turn_to(worker, tag);
        self.start(worker, plan);
    }

    /// Asks once more, also if the user wanted to keep this picture here.
    pub fn refine(&mut self, worker: &mut impl Worker, plan: Plan) {
        if self.decision == Some(Decision::Stay) {
            self.decision = None;
        }
        self.run(worker, plan, Scope::Again);
    }

    /// Whoever translates gets everything but the card numbers and keys.
    pub fn cover(&mut self, worker: &mut impl Worker, plan: Plan) {
        self.decision = Some(Decision::Cover);
        self.run(worker, plan, Scope::Rest);
    }

    /// Nobody gets anything, whatever else happens to this picture.
    pub fn stay(&mut self) {
        self.decision = Some(Decision::Stay);
        self.conclude(Status::Done(None));
    }

    pub fn retry(&mut self, worker: &mut impl Worker, plan: Plan) {
        self.run(worker, plan, Scope::Rest);
    }

    /// Nothing goes on after this.
    pub fn close(&mut self, worker: &mut impl Worker) {
        self.stop(worker);
        self.stop_writing(worker, None);
        self.news.clear();
    }

    fn stop(&mut self, worker: &mut impl Worker) {
        if let Some(number) = self.running.take() {
            worker.stop(number);
        }
    }

    fn run(&mut self, worker: &mut impl Worker, plan: Plan, scope: Scope) {
        let Plan { mut job, role } = plan;
        self.stop(worker);
        self.held.clear();
        self.role = role;
        if let Some(chosen) = &self.chosen {
            (job.target, job.second) = (chosen.clone(), chosen.clone());
        }
        // The user may have chosen another language in the settings since the last job.
        if self.page.is_some() && !self.is_in(&job.target) && !self.is_in(&job.second) {
            let target = job.target.clone();
            self.turn_to(worker, &target);
        }
        match self.decision {
            Some(Decision::Stay) => {
                job.model.take().into_iter().for_each(|access| wipe(access.key));
                job.assistant = None;
            }
            Some(Decision::Cover) => job.secrets = SecretPolicy::Cover,
            None => {}
        }
        self.asked = job.model.as_ref().map(without_key);
        job.finished = self.translated_by(match scope {
            Scope::Everything | Scope::Again => &[Origin::User],
            Scope::Rest => &[Origin::Model, Origin::User],
        });
        job.lettered = (scope != Scope::Everything && self.has_words()).then(|| self.complete());
        job.page.clone_from(&self.page);
        self.say(self.beginning(&job, role));
        self.running = Some(worker.translate(job));
    }

    fn beginning(&self, job: &TranslateJob, role: Role) -> Status {
        match role {
            _ if job.page.is_none() => Status::Reading,
            Role::Used(helper) if job.is_refined() => Status::Refining(helper),
            _ => Status::Translating,
        }
    }

    /// All words are in a language that is not wanted any more, and so is the page.
    fn turn_to(&mut self, worker: &mut impl Worker, tag: &str) {
        let late: Vec<u32> = self.writing.values().copied().collect();
        self.stop_writing(worker, None);
        if let Some(page) = &mut self.page {
            tag.clone_into(&mut page.target);
        }
        self.outdate();
        // Whoever waits for the words learns that there are none.
        self.changed(late);
    }

    pub(super) fn outdate(&mut self) {
        self.stale = self.words.keys().copied().collect();
        self.restored.clear();
    }

    /// The blocks whose words are in the picture already and not cut off.
    fn complete(&self) -> Vec<u32> {
        let is_complete =
            |id: &u32| self.shown(*id).is_some_and(|words| !words.block.is_truncated) && !self.stale.contains(id);
        self.words.keys().copied().filter(is_complete).collect()
    }

    /// The blocks that somebody of these has translated, into the language that is wanted now.
    fn translated_by(&self, origins: &[Origin]) -> Vec<u32> {
        let is_done = |id: &u32| {
            self.words.get(id).is_some_and(|words| origins.contains(&words.block.origin)) && !self.stale.contains(id)
        };
        self.words.keys().copied().filter(is_done).collect()
    }
}
