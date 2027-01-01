//! What can be done with a single block: finding it, reading all of it, and changing its words.

use screenshot_reading::Area as Part;
use screenshot_settings::key;
use screenshot_translation::{Glossary, PageBlock};
use windows::core::Result;

use super::hands::{REST_TIMER, set_timer, stop_timer};
use super::{Around, Deed, Session, sides};
use crate::canvas::Easel;
use crate::geometry::Area;
use crate::resident::is_listening;
use crate::translation::card::{self, BlockCard, Contents};
use crate::translation::places::Target;

/// How long the pointer has to rest on words that do not fit into their place, in milliseconds.
const REST: u32 = 450;

impl Session {
    /// Everything that was read can be pressed, also what stays as it is.
    pub(super) fn offer_blocks(&mut self, easel: &Easel) -> Result<()> {
        let target = |block: &PageBlock| {
            let words = self.work.translated(block.id).map(|words| words.area).filter(|area| area.content() > 0.0);
            let areas = [Some(block.area), words].into_iter().flatten();
            let corners = areas.flat_map(|area| [(area.x, area.y), (area.right(), area.bottom())]);
            Target { id: block.id, place: Part::around(corners).unwrap_or(block.area) }
        };
        self.targets = self.work.blocks().iter().map(target).collect();
        self.mark(easel)
    }

    fn target(&self, id: u32) -> Option<Part> {
        self.targets.iter().find(|target| target.id == id).map(|target| target.place)
    }

    /// Outlines what the pointer and the keyboard have reached.
    pub(super) fn mark(&self, easel: &Easel) -> Result<()> {
        let focused = self.focused.filter(|_| self.is_walking);
        let places = [self.pointed, focused].map(|id| id.and_then(|id| self.target(id)));
        self.stage.mark(easel, &self.content, places)
    }

    // MARK: The pointer

    pub(super) fn hover(&mut self, easel: &Easel, id: Option<u32>) -> Result<()> {
        if id == self.pointed {
            return Ok(());
        }
        self.pointed = id;
        // The next Tab goes on from where the last one was.
        self.is_walking &= id.is_none();
        self.mark(easel)?;
        self.hush()?;
        if self.card.is_none() && id.is_some_and(|id| self.hidden_words(id).is_some()) {
            set_timer(self.stage.window(), REST_TIMER, REST);
        }
        Ok(())
    }

    /// Opens the card of a block, or closes the one that is open.
    pub(super) fn click(&mut self, easel: &Easel, id: Option<u32>) -> Result<()> {
        let last = self.card.as_ref().map(BlockCard::id);
        self.close_card(easel, true)?;
        match id.filter(|_| id != last) {
            Some(id) => self.open_card(easel, id),
            None => Ok(()),
        }
    }

    // MARK: The keyboard

    /// From one block to the next, in the order people read them.
    pub(super) fn walk(&mut self, easel: &Easel, is_forward: bool) -> Result<()> {
        let blocks = self.work.blocks();
        let count = blocks.len();
        if count == 0 {
            return Ok(());
        }
        let last = self.focused.and_then(|id| blocks.iter().position(|block| block.id == id));
        let block = &blocks[match (last, is_forward) {
            (Some(last), true) => (last + 1) % count,
            (Some(last), false) => (last + count - 1) % count,
            (None, true) => 0,
            (None, false) => count - 1,
        }];
        // Every program can read the title of a window, so a text only gets there for somebody who needs it.
        if is_listening() {
            self.stage.announce(self.work.words_for(block));
        }
        let id = block.id;
        (self.focused, self.is_walking) = (Some(id), true);
        self.mark(easel)?;
        self.hush()?;
        self.explain(easel, id)
    }

    // MARK: Words without enough room

    fn hidden_words(&self, id: u32) -> Option<&str> {
        let words = &self.work.shown(id)?.block;
        (words.is_truncated || words.area.content() <= 0.0).then_some(words.text.as_str())
    }

    /// Where a block is on the desktop.
    pub(super) fn area_of(&self, id: u32) -> Option<Area> {
        self.target(id).map(|place| self.on_desktop(place))
    }

    /// Shows all words of a block if they did not fit into its place.
    fn explain(&mut self, easel: &Easel, id: u32) -> Result<()> {
        let words = self.hidden_words(id).filter(|_| self.card.is_none()).map(str::to_owned);
        let Some((words, place)) = words.zip(self.area_of(id)) else { return Ok(()) };
        let limits = self.limits();
        self.stage.explain(easel, &words, place, limits)
    }

    /// The pointer has not moved to another block for a while.
    pub(super) fn rest(&mut self, easel: &Easel) -> Result<()> {
        stop_timer(self.stage.window(), REST_TIMER);
        self.pointed.map_or(Ok(()), |id| self.explain(easel, id))
    }

    pub(super) fn hush(&self) -> Result<()> {
        stop_timer(self.stage.window(), REST_TIMER);
        self.stage.hush()
    }

    // MARK: The card

    fn contents_of(&self, id: u32) -> Option<Contents> {
        let block = self.work.block(id)?;
        let translation = self.work.translated(id).map_or(&block.text, |words| &words.text);
        Some(Contents {
            original: block.text.clone(),
            translation: translation.clone(),
            is_restored: self.work.is_restored(id),
        })
    }

    pub(super) fn open_card(&mut self, easel: &Easel, id: u32) -> Result<()> {
        let Some((contents, place)) = self.contents_of(id).zip(self.area_of(id)) else { return Ok(()) };
        self.close_card(easel, true)?;
        self.hush()?;
        self.focused = Some(id);
        let places = (place, self.limits());
        let card = BlockCard::new(easel, (id, contents), places, self.ground.scale, self.manner)?;
        card.show(None);
        card.take_keyboard();
        self.report("translation-card", sides(card.place()));
        self.card = Some(card);
        Ok(())
    }

    /// What was typed gets into the picture unless the user wants to leave it.
    pub(super) fn close_card(&mut self, easel: &Easel, keeps_text: bool) -> Result<()> {
        let Some(card) = self.card.take() else { return Ok(()) };
        if let Some(text) = card.changed_text().filter(|_| keeps_text) {
            self.work.write(&mut self.bench, &text, card.id(), self.content.scale());
        }
        // The words may come when somebody is typing somewhere else already.
        if card.has_keyboard() {
            self.stage.take_keyboard();
        }
        drop(card);
        self.report("translation-card-closed", Vec::new());
        self.mark(easel)
    }

    /// These blocks have other words.
    pub(super) fn follow_card(&mut self, easel: &Easel, ids: &[u32]) -> Result<()> {
        let Some((id, is_writing)) = self.card.as_ref().map(|card| (card.id(), card.is_writing())) else {
            return Ok(());
        };
        if !ids.contains(&id) {
            return Ok(());
        }
        if is_writing {
            // What was typed is in the picture now.
            return self.close_card(easel, false);
        }
        let contents = self.contents_of(id);
        match (contents, &mut self.card) {
            (Some(contents), Some(card)) => card.update(easel, contents),
            _ => Ok(()),
        }
    }

    pub(super) fn act_on_card(&mut self, around: &mut Around<'_>, deed: card::Deed) -> Result<()> {
        let Some(id) = self.card.as_ref().map(BlockCard::id) else { return Ok(()) };
        match deed {
            card::Deed::Copy(text) => self.deeds.push(Deed::CopyText(text)),
            card::Deed::Write(text) => self.work.write(&mut self.bench, &text, id, self.content.scale()),
            card::Deed::Restore(is_restored) => self.work.restore(id, is_restored),
            card::Deed::Learn(word, meaning) => return self.learn(around, &word, &meaning),
            card::Deed::Command(command) => return self.perform(around, command),
            card::Deed::Close => return self.close_card(around.easel, false),
        }
        Ok(())
    }

    /// Translates a word in a certain way from now on, here and everywhere else.
    fn learn(&mut self, around: &mut Around<'_>, word: &str, meaning: &str) -> Result<()> {
        let mut glossary = Glossary::read(&around.settings.get(&key::GLOSSARY));
        let is_kept = glossary.set(word, Some(meaning));
        if let Some(card) = &mut self.card {
            card.learned(around.easel, (!is_kept).then(|| glossary.entries().len()))?;
        }
        if !is_kept {
            return Ok(());
        }
        around.settings.set(&key::GLOSSARY, glossary.text());
        self.deeds.push(Deed::Change(key::GLOSSARY.name));
        self.start(around)
    }
}
