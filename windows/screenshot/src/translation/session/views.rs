//! What of the translation is shown, and where that is.

use screenshot_settings::{TranslationView, key};
use windows::core::Result;

use super::hands::{FOLD_TIMER, SETTLE_TIMER, SWEEP_TIMER, set_timer, stop_timer};
use super::{Around, Deed, Session, sides, survey};
use crate::canvas::Easel;
use crate::geometry::Area;
use crate::report::now;
use crate::translation::bar::{Bar, Stand};
use crate::translation::command::Mode;
use crate::translation::motion::TIME;
use crate::translation::pair::{Pair, TITLE};
use crate::translation::places::{Ground, moved_to, nearest};

/// How long nothing has to move until the bar finds a better place, in milliseconds.
const SETTLE: u32 = 120;
/// Longer than anything takes to fade away.
const SWEEP: u32 = 300;

impl Session {
    // MARK: Original, translation, both

    /// What the user has chosen. The settings only remember whether that was both.
    pub(super) fn show(&mut self, around: &mut Around<'_>, mode: Mode) -> Result<()> {
        self.wants_both = false;
        let view = if mode == Mode::Both { TranslationView::Both } else { TranslationView::Translation };
        if around.settings.get(&key::TRANSLATE_VIEW) != view {
            around.settings.set(&key::TRANSLATE_VIEW, view);
            self.deeds.push(Deed::Change(key::TRANSLATE_VIEW.name));
        }
        self.stage.announce(mode.name());
        self.change(around.easel, mode)
    }

    pub(super) fn change(&mut self, easel: &Easel, mode: Mode) -> Result<()> {
        if mode == self.mode {
            return Ok(());
        }
        let before = std::mem::replace(&mut self.mode, mode);
        self.stage.show_original(mode == Mode::Original || self.is_peeking)?;
        if mode == Mode::Both {
            self.unfold(easel)?;
        } else if before == Mode::Both {
            self.fold(easel)?;
        }
        self.report("translation-view", vec![now(), mode as i64]);
        self.refresh_bar(easel)
    }

    /// Shows the original for as long as Alt is held down.
    pub(super) fn peek(&mut self, is_held: bool) -> Result<()> {
        if self.is_peeking == is_held {
            return Ok(());
        }
        self.is_peeking = is_held;
        self.stage.show_original(self.mode == Mode::Original || is_held)
    }

    /// The original comes out from behind the translation, and both find their place next to each other.
    fn unfold(&mut self, easel: &Easel) -> Result<()> {
        self.close_card(easel, true)?;
        self.hush()?;
        stop_timer(self.stage.window(), FOLD_TIMER);
        let size = self.ground.size_of(self.content.size(), self.content.scale());
        let pair = Pair::new(size, self.place, &self.ground);
        self.pair = Some(pair);
        self.stage.unfold(easel, &self.content, pair, &self.work.all_shown())?;
        self.name_languages(easel)?;
        self.mark(easel)?;
        self.place_bar(easel)
    }

    /// Both go back to where the translation was alone, one behind the other.
    fn fold(&mut self, easel: &Easel) -> Result<()> {
        self.close_card(easel, true)?;
        self.hush()?;
        self.pair = None;
        self.stage.fold(easel, &self.content, self.place, &self.work.all_shown())?;
        self.mark(easel)?;
        self.place_bar(easel)?;
        if self.manner.is_calm {
            return self.stage.forget_original(easel, &self.content);
        }
        set_timer(self.stage.window(), FOLD_TIMER, TIME);
        Ok(())
    }

    /// The original is behind the translation again.
    pub(super) fn end_fold(&mut self, easel: &Easel) -> Result<()> {
        stop_timer(self.stage.window(), FOLD_TIMER);
        if self.pair.is_some() { Ok(()) } else { self.stage.forget_original(easel, &self.content) }
    }

    /// Takes away what has faded by now, and looks again later if something still has to.
    pub(super) fn sweep(&mut self) -> Result<()> {
        self.stage.sweep()?;
        if !self.stage.is_fading() {
            stop_timer(self.stage.window(), SWEEP_TIMER);
        }
        Ok(())
    }

    pub(super) fn sweep_soon(&self) {
        if self.stage.is_fading() {
            set_timer(self.stage.window(), SWEEP_TIMER, SWEEP);
        }
    }

    // MARK: Places

    /// The part of the monitor that the bar and the card may cover.
    pub(super) fn limits(&self) -> Area {
        if self.covers_all { self.ground.all } else { self.ground.free }
    }

    /// Everything that the bar must not cover.
    fn frame(&self) -> Area {
        self.pair.map_or(self.place, |pair| pair.frame(self.ground.pixels(TITLE)))
    }

    fn place_bar(&mut self, easel: &Easel) -> Result<()> {
        self.bar.stand_by(easel, self.frame(), self.limits())?;
        let place = self.bar.place();
        self.report("translation-bar", sides(place));
        Ok(())
    }

    /// Everything goes somewhere else. The bar comes along, and finds a better place once nothing moves any more.
    pub(super) fn move_by(&mut self, easel: &Easel, dx: i32, dy: i32) -> Result<()> {
        if self.covers_all || (dx, dy) == (0, 0) {
            return Ok(());
        }
        self.close_card(easel, true)?;
        self.hush()?;
        self.place = self.place.moved(dx, dy);
        self.pair = self.pair.map(|pair| pair.moved(dx, dy));
        self.stage.move_by(dx, dy)?;
        self.bar.move_by(dx, dy)?;
        set_timer(self.stage.window(), SETTLE_TIMER, SETTLE);
        Ok(())
    }

    /// Nothing has moved for a while, or the monitors have changed.
    pub(super) fn settle(&mut self, easel: &Easel) -> Result<()> {
        stop_timer(self.stage.window(), SETTLE_TIMER);
        let ((grounds, bounds), frame) = (survey(), self.frame());
        let Some(ground) = nearest(&grounds, frame.middle()).map(|index| grounds[index]) else { return Ok(()) };
        if ground != self.ground || bounds != self.bounds {
            return self.stand_on(easel, ground, bounds);
        }
        if !ground.all.contains(frame.middle()) {
            // Nobody finds it again where there is no monitor.
            let back = frame.kept_within(ground.free);
            self.move_by(easel, back.left - frame.left, back.top - frame.top)?;
        }
        self.place_bar(easel)
    }

    /// The picture is on another monitor. It looks as large there as it did before.
    fn stand_on(&mut self, easel: &Easel, ground: Ground, bounds: Area) -> Result<()> {
        self.close_card(easel, true)?;
        self.place = moved_to(self.place, &self.ground, &ground);
        (self.ground, self.bounds) = (ground, bounds);
        self.covers_all = ground.all.shared_with(self.place) == Some(ground.all);
        self.stage.forget_original(easel, &self.content)?;
        self.stage.stand_on(easel, ground, bounds, self.covers_all)?;
        self.stage.put(easel, &self.content, self.place)?;
        self.stage.wear(easel, &self.content, &self.work.all_shown())?;
        self.renew_bar(easel)?;
        if self.pair.is_some() { self.unfold(easel) } else { self.mark(easel) }
    }

    /// Another one that is as sharp as this monitor.
    fn renew_bar(&mut self, easel: &Easel) -> Result<()> {
        let stand = Stand { around: self.frame(), limits: self.limits(), scale: self.ground.scale, ..self.bar.stand() };
        let bar = Bar::new(easel, self.stage.layers(), self.bar.state().clone(), stand)?;
        std::mem::replace(&mut self.bar, bar).vanish(self.stage.layers())?;
        self.bar.appear(easel, None)?;
        if self.absence.is_some() {
            self.bar.raise(false);
        }
        Ok(())
    }
}
