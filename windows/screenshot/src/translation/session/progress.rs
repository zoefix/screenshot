//! Has the work done, and shows how far it is.

use screenshot_settings::Settings;
use screenshot_translation::{PageBlock, Said, name_of};
use windows::core::Result;

use super::hands::{SAID_TIMER, SECOND_TIMER, set_timer, stop_timer};
use super::{Around, Deed, Session};
use crate::canvas::Easel;
use crate::report::now;
use crate::resident::is_listening;
use crate::translation::bar::{Button, State};
use crate::translation::command::Mode;
use crate::translation::content::Words;
use crate::translation::keys::KeyRing;
use crate::translation::plan::{Plan, Planner, remember_refused};
use crate::translation::status::{Notice, Status};
use crate::translation::work::News;

/// How many seconds the program that reads may say nothing. Otherwise it does so twice in each of them.
const PATIENCE: u32 = 20;

impl Session {
    // MARK: Who translates

    pub(super) fn plan(&mut self, settings: &Settings) -> Plan {
        let plan = Planner { settings, user: &self.user, keys: &KeyRing }.plan(self.content.scale(), &self.programs);
        self.target.clone_from(&plan.job.target);
        plan
    }

    /// Begins, or begins again with what the settings say by now.
    pub(super) fn start(&mut self, around: &mut Around<'_>) -> Result<()> {
        let plan = self.plan(around.settings);
        self.work.start(&mut self.bench, plan);
        self.watch();
        self.follow(around)
    }

    /// The program has said something, in the run with this number, or it has ended.
    pub fn hear(&mut self, around: &mut Around<'_>, run: u32, said: Said) -> Result<()> {
        if !self.bench.hear(run, &said) {
            return Ok(());
        }
        self.silence = 0;
        match said {
            Some((answer, pixels)) => self.work.hear(answer, pixels),
            None => self.work.lose(),
        }
        self.follow(around)
    }

    /// Shows what has changed.
    pub(super) fn follow(&mut self, around: &mut Around<'_>) -> Result<()> {
        // What is shown may lead to something new: a card closes, and the original comes back.
        loop {
            let news = self.work.take_news();
            if news.is_empty() {
                return Ok(());
            }
            for news in news {
                match news {
                    News::Page => self.take_page(around.easel)?,
                    News::Words(ids) => self.take_words(around.easel, &ids)?,
                    News::Status => self.take_status(around.easel)?,
                }
            }
            if let Some((asked, refused)) = self.work.take_refused() {
                let name = remember_refused(around.settings, &self.user.country, &asked, &refused);
                self.deeds.extend(name.map(Deed::Change));
            }
            self.watch();
            self.refresh_bar(around.easel)?;
        }
    }

    fn take_page(&mut self, easel: &Easel) -> Result<()> {
        let is_open = |block: &&PageBlock| !block.is_kept && self.work.translated(block.id).is_none();
        let open: Vec<&PageBlock> = self.work.blocks().iter().filter(is_open).collect();
        let counts = vec![now(), self.work.blocks().len() as i64, open.len() as i64];
        self.stage.glow(easel, &self.content, &open)?;
        self.sweep_soon();
        self.report("translation-page", counts);
        self.offer_blocks(easel)
    }

    fn take_words(&mut self, easel: &Easel, ids: &[u32]) -> Result<()> {
        let changes: Vec<(u32, Option<&Words>)> = ids.iter().map(|id| (*id, self.work.shown(*id))).collect();
        self.stage.change(easel, &self.content, &changes)?;
        self.sweep_soon();
        let count = self.work.blocks().iter().filter(|block| self.work.shown(block.id).is_some()).count();
        self.report("translation-words", vec![now(), count as i64]);
        self.offer_blocks(easel)?;
        self.follow_card(easel, ids)?;
        if self.wants_both && self.work.has_words() {
            self.wants_both = false;
            self.change(easel, Mode::Both)?;
        }
        Ok(())
    }

    fn take_status(&mut self, easel: &Easel) -> Result<()> {
        let status = self.work.status();
        self.silence = 0;
        self.stage.set_reading(easel, status == Status::Reading)?;
        if !status.is_busy() {
            self.stage.end_glow(easel)?;
            self.sweep_soon();
            let way = match status {
                Status::Done(Some(_)) => 0,
                Status::Done(None) => 1,
                _ => 2,
            };
            self.report("translation-done", vec![now(), way]);
        }
        if status == Status::Notice(Notice::Unwritten)
            && let Some(card) = &mut self.card
        {
            card.set_writing(easel, false)?;
        }
        // Nobody wants to hear every second of it.
        if is_listening() && !matches!(status, Status::Waiting(..)) {
            self.stage.announce(&status.text());
        }
        Ok(())
    }

    /// Counts the seconds as long as there is a reason to.
    fn watch(&mut self) {
        let is_needed = matches!(self.work.status(), Status::Reading | Status::Waiting(..));
        if is_needed == self.is_counting {
            return;
        }
        self.is_counting = is_needed;
        if is_needed {
            set_timer(self.stage.window(), SECOND_TIMER, 1000);
        } else {
            stop_timer(self.stage.window(), SECOND_TIMER);
        }
    }

    /// A second has gone by.
    pub(super) fn count(&mut self, around: &mut Around<'_>) -> Result<()> {
        self.silence += 1;
        if self.work.status() == Status::Reading && self.silence > PATIENCE {
            self.bench.end();
            self.work.lose();
        } else {
            self.work.tick();
        }
        self.follow(around)
    }

    // MARK: The bar

    /// The names of the languages, the first one as soon as somebody knows it.
    fn languages(&self) -> (Option<String>, String) {
        let target = self.work.target().unwrap_or(&self.target);
        (self.work.source().map(name_of), name_of(target))
    }

    pub(super) fn name_languages(&mut self, easel: &Easel) -> Result<()> {
        let (source, target) = self.languages();
        self.stage.name(easel, [source.as_deref(), Some(&target)])
    }

    pub(super) fn refresh_bar(&mut self, easel: &Easel) -> Result<()> {
        let (source, target) = self.languages();
        let state = State {
            mode: self.mode,
            status: self.work.status(),
            source,
            target,
            has_picture: self.work.has_words(),
            has_text: !self.work.blocks().is_empty(),
        };
        if *self.bar.state() == state {
            return Ok(());
        }
        self.name_languages(easel)?;
        self.bar.show(easel, state)
    }

    /// Says on a button for a moment that it has worked.
    pub(super) fn say_done(&mut self, easel: &Easel, button: Button) -> Result<()> {
        /// In milliseconds.
        const SAID: u32 = 1200;
        set_timer(self.stage.window(), SAID_TIMER, SAID);
        self.bar.confirm(easel, Some(button))
    }
}
