//! One picture on its way into another language: what is known about it, and what the user has changed. Knows nothing
//! about windows, settings and processes.

mod asking;
#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;

use screenshot_translate::is_same;
use screenshot_translation::{
    Answer, LetterJob, LetteredBlock, ModelAccess, ModelWish, Origin, Outcome, PageBlock, TranslateJob,
    TranslationPage, TranslationProblem,
};

use super::content::{Sheet, Words};
use super::helper::Helper;
use super::sound;
use super::status::{Notice, Role, Status};
use super::text;

/// Whoever does the work. The answers come with the number that is returned.
pub trait Worker {
    fn translate(&mut self, job: TranslateJob) -> u32;
    fn letter(&mut self, job: LetterJob) -> u32;
    fn stop(&mut self, number: u32);
}

/// What has changed, for whoever shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum News {
    /// The texts of the picture are known.
    Page,
    /// These blocks have other words, or none any more. In the order people read them.
    Words(Vec<u32>),
    Status,
}

/// What the user has said about card numbers and keys in this picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Decision {
    Cover,
    Stay,
}

pub struct Translation {
    size: (u32, u32),
    page: Option<TranslationPage>,
    words: BTreeMap<u32, Words>,
    /// Blocks that the user wants to see as they were.
    restored: BTreeSet<u32>,
    status: Status,
    /// Goes up with every change of what the picture shows.
    edition: u32,
    role: Role,
    /// Whom the last job has asked, without the key.
    asked: Option<ModelAccess>,
    refused: Vec<ModelWish>,
    /// The language that the user has chosen for this picture.
    chosen: Option<String>,
    decision: Option<Decision>,
    /// Words in a language that is not wanted any more. They stay until there are others.
    stale: BTreeSet<u32>,
    /// What this computer says about blocks that a model has translated already and is looking at once more.
    held: BTreeMap<u32, Words>,
    /// How the last job has ended. What happens to a single block only covers it for a while.
    conclusion: Status,
    /// The job that is under way.
    running: Option<u32>,
    /// By the number of the request: the blocks that get words of the user.
    writing: BTreeMap<u32, u32>,
    news: Vec<News>,
}

impl fmt::Debug for Translation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Translation").field("status", &self.status).finish_non_exhaustive()
    }
}

impl Translation {
    /// For a picture with so many pixels.
    pub fn new(size: (u32, u32)) -> Self {
        Self {
            size,
            page: None,
            words: BTreeMap::new(),
            restored: BTreeSet::new(),
            status: Status::Reading,
            edition: 0,
            role: Role::Unwanted,
            asked: None,
            refused: Vec::new(),
            chosen: None,
            decision: None,
            stale: BTreeSet::new(),
            held: BTreeMap::new(),
            conclusion: Status::Done(None),
            running: None,
            writing: BTreeMap::new(),
            news: Vec::new(),
        }
    }

    // MARK: What there is

    pub fn status(&self) -> Status {
        self.status
    }

    pub fn edition(&self) -> u32 {
        self.edition
    }

    /// Everything that was read, in the order people read it.
    pub fn blocks(&self) -> &[PageBlock] {
        self.page.as_ref().map_or(&[], |page| &page.blocks)
    }

    pub fn block(&self, id: u32) -> Option<&PageBlock> {
        self.blocks().iter().find(|block| block.id == id)
    }

    /// The translation of a block, even if the user wants to see the original.
    pub fn translated(&self, id: u32) -> Option<&LetteredBlock> {
        self.words.get(&id).map(|words| &words.block)
    }

    pub fn is_restored(&self, id: u32) -> bool {
        self.restored.contains(&id)
    }

    /// What a block shows in place of its original.
    pub fn shown(&self, id: u32) -> Option<&Words> {
        self.words.get(&id).filter(|_| !self.is_restored(id))
    }

    /// What is written in the place of a block at the moment.
    pub fn words_for<'a>(&'a self, block: &'a PageBlock) -> &'a str {
        self.shown(block.id).map_or(block.text.as_str(), |words| words.block.text.as_str())
    }

    pub fn has_words(&self) -> bool {
        !self.words.is_empty()
    }

    /// Everything that belongs into the picture at this moment.
    pub fn all_shown(&self) -> Vec<Words> {
        self.blocks().iter().filter_map(|block| self.shown(block.id)).cloned().collect()
    }

    /// BCP 47: the language of most of the text, if anybody knows.
    pub fn source(&self) -> Option<&str> {
        self.page.as_ref()?.source.as_deref()
    }

    /// BCP 47: the language that the picture is translated into, or will be, as far as that is known in here.
    pub fn target(&self) -> Option<&str> {
        self.page.as_ref().map(|page| page.target.as_str()).or(self.chosen.as_deref())
    }

    /// Everything as one text: the translations, and what had to stay as it was.
    pub fn text(&self) -> String {
        text::joined(self.blocks().iter().map(|block| (block, self.words_for(block))))
    }

    /// Somebody who is ready, but has not translated what there is to see.
    pub fn idle_helper(&self) -> Option<Helper> {
        let Role::Used(helper) = self.role else { return None };
        let has_rest = !self.blocks().is_empty() && !self.status.is_busy() && self.status != Status::Done(Some(helper));
        has_rest.then_some(helper)
    }

    pub fn take_news(&mut self) -> Vec<News> {
        std::mem::take(&mut self.news)
    }

    /// What a model does not accept, so that it gets no more requests with that: each of them would come back.
    pub fn take_refused(&mut self) -> Option<(ModelAccess, Vec<ModelWish>)> {
        let refused = std::mem::take(&mut self.refused);
        self.asked.clone().filter(|_| !refused.is_empty()).map(|asked| (asked, refused))
    }

    // MARK: What the user changes

    /// Shows the original of a single block, or its translation again.
    pub fn restore(&mut self, id: u32, is_restored: bool) {
        let has_changed = if is_restored { self.restored.insert(id) } else { self.restored.remove(&id) };
        if has_changed {
            self.changed([id]);
        }
    }

    /// Puts words of the user into the picture. Without any, the original comes back. `scale` is how many pixels of the
    /// picture make a point.
    pub fn write(&mut self, worker: &mut impl Worker, text: &str, id: u32, scale: f64) {
        let text: String = text.trim().chars().take(sound::LONGEST).collect();
        let Some(page) = self.page.clone().filter(|_| self.block(id).is_some()) else { return };
        if self.status == Status::Notice(Notice::Unwritten) {
            self.say(self.conclusion);
        }
        if text.is_empty() {
            self.restored.insert(id);
            return self.changed([id]);
        }
        self.stop_writing(worker, Some(id));
        let number = worker.letter(LetterJob { scale, page, texts: BTreeMap::from([(id, text)]) });
        self.writing.insert(number, id);
    }

    /// For one block, or for all of them.
    fn stop_writing(&mut self, worker: &mut impl Worker, block: Option<u32>) {
        self.writing.retain(|number, known| {
            let is_over = block.is_none_or(|block| block == *known);
            if is_over {
                worker.stop(*number);
            }
            !is_over
        });
    }

    // MARK: What comes back

    /// `pixels` are those behind an answer.
    pub fn hear(&mut self, answer: Answer, pixels: Vec<u8>) {
        match answer {
            Answer::Lettered { id, width, height, blocks } => {
                let Some(sheet) = Sheet::new(width, height, pixels).map(Arc::new) else { return };
                if let Some(block) = self.writing.get(&id).copied() {
                    self.take_written(&blocks, &sheet, block);
                } else if self.running == Some(id) {
                    self.take_words(blocks, &sheet);
                }
            }
            Answer::Done { id, .. } | Answer::Failed { id, .. } if self.writing.contains_key(&id) => {
                // Nothing has come before this.
                self.writing.remove(&id);
                self.say(Status::Notice(Notice::Unwritten));
            }
            Answer::Page { id, page } if self.running == Some(id) => self.take_page(*page),
            Answer::Refining { id } if self.running == Some(id) => {
                if let Role::Used(helper) = self.role {
                    self.say(Status::Refining(helper));
                }
            }
            Answer::Waiting { id, seconds } if self.running == Some(id) => {
                if let Role::Used(helper) = self.role {
                    self.say(Status::Waiting(helper, seconds.ceil().clamp(1.0, 3600.0) as u32));
                }
            }
            Answer::Done { id, outcome } if self.running == Some(id) => self.end(Some(&outcome)),
            Answer::Failed { id, .. } if self.running == Some(id) => self.end(None),
            // About something that nobody waits for any more, or for somebody else.
            _ => {}
        }
    }

    /// Whoever does the work is gone, and everything that was under way with them.
    pub fn lose(&mut self) {
        let was_writing = !std::mem::take(&mut self.writing).is_empty();
        if self.running.is_some() {
            self.end(None);
        } else if was_writing {
            self.say(Status::Notice(Notice::Unwritten));
        }
    }

    /// A second has gone by.
    pub fn tick(&mut self) {
        if let Status::Waiting(helper, seconds) = self.status
            && seconds > 1
        {
            self.say(Status::Waiting(helper, seconds - 1));
        }
    }

    fn take_page(&mut self, page: TranslationPage) {
        let page = sound::page(self.size, page);
        // Which of the two languages it is depends on the text as well.
        if self.page.as_ref().is_some_and(|last| last.target != page.target) {
            self.outdate();
        }
        let open: BTreeSet<u32> = page.blocks.iter().filter(|block| !block.is_kept).map(|block| block.id).collect();
        self.page = Some(page);
        if self.status == Status::Reading {
            self.say(Status::Translating);
        }
        self.news.push(News::Page);
        // What stays as it is by now has no translation any more, unless it was the user who wrote it.
        let is_over =
            |(id, words): (&u32, &Words)| (!open.contains(id) && words.block.origin != Origin::User).then_some(*id);
        let over: Vec<u32> = self.words.iter().filter_map(is_over).collect();
        self.drop_words(over);
    }

    fn take_words(&mut self, blocks: Vec<LetteredBlock>, sheet: &Arc<Sheet>) {
        let mut new = Vec::new();
        for block in blocks {
            let id = block.id;
            if self.block(id).is_none() || !sound::is_block(self.size, &block, sheet) {
                continue;
            }
            let before = self.words.get(&id).filter(|_| !self.stale.contains(&id)).map(|words| words.block.origin);
            // Nothing that comes later is better than what the user has written.
            if before == Some(Origin::User) {
                continue;
            }
            let is_lesser = before == Some(Origin::Model) && block.origin == Origin::Dictionary;
            let words = Words { block, sheet: sheet.clone() };
            if is_lesser && matches!(self.role, Role::Used(_)) {
                self.held.insert(id, words);
                continue;
            }
            self.words.insert(id, words);
            self.held.remove(&id);
            self.stale.remove(&id);
            new.push(id);
        }
        self.changed(new);
    }

    /// The words of the user for a block.
    fn take_written(&mut self, blocks: &[LetteredBlock], sheet: &Arc<Sheet>, id: u32) {
        self.writing.retain(|_, block| *block != id);
        let Some(block) = blocks.iter().find(|block| block.id == id && sound::is_block(self.size, block, sheet)) else {
            return self.say(Status::Notice(Notice::Unwritten));
        };
        let block = LetteredBlock { origin: Origin::User, ..block.clone() };
        self.words.insert(id, Words { block, sheet: sheet.clone() });
        self.held.remove(&id);
        self.stale.remove(&id);
        self.restored.remove(&id);
        self.changed([id]);
    }

    fn end(&mut self, outcome: Option<&Outcome>) {
        self.running = None;
        // Nobody has found anything better for these.
        let held = std::mem::take(&mut self.held);
        let ids: Vec<u32> = held.keys().copied().collect();
        self.words.extend(held);
        self.changed(ids);
        let stale = std::mem::take(&mut self.stale);
        self.drop_words(stale);
        let Some(outcome) = outcome else { return self.conclude(Status::Notice(Notice::Failed)) };
        // When it has not helped to leave something out, it may have been something else.
        if outcome.model_problem.is_none() {
            self.refused.clone_from(&outcome.refused);
        }
        let has_stayed = self.decision == Some(Decision::Stay);
        if has_stayed && outcome.problem == Some(TranslationProblem::NobodyToAsk) {
            // That nobody was asked is what the user wanted.
            return self.conclude(Status::Done(None));
        }
        self.conclude(Status::ended(outcome, self.role));
    }

    // MARK: Keeping track

    fn conclude(&mut self, status: Status) {
        self.conclusion = status;
        self.say(status);
    }

    fn say(&mut self, status: Status) {
        if self.status != status {
            self.status = status;
            self.news.push(News::Status);
        }
    }

    fn drop_words(&mut self, ids: impl IntoIterator<Item = u32>) {
        let ids: Vec<u32> = ids.into_iter().collect();
        for id in &ids {
            self.words.remove(id);
            self.restored.remove(id);
        }
        self.changed(ids);
    }

    fn changed(&mut self, ids: impl IntoIterator<Item = u32>) {
        let ids: BTreeSet<u32> = ids.into_iter().collect();
        if ids.is_empty() || self.page.is_none() {
            return;
        }
        self.edition += 1;
        let ordered = self.blocks().iter().map(|block| block.id).filter(|id| ids.contains(id)).collect();
        self.news.push(News::Words(ordered));
    }

    /// Whether a language means the same as the one that the page is in.
    fn is_in(&self, tag: &str) -> bool {
        self.page.as_ref().is_some_and(|page| is_same(&page.target, tag))
    }
}
