//! What can be done with a translation as a whole.

use screenshot_settings::{Settings, key};
use screenshot_translate::is_same;
use windows::core::Result;

use super::{Absence, Around, Deed, Session, Way};
use crate::canvas::Easel;
use crate::geometry::Point;
use crate::texts;
use crate::translation::bar::Button;
use crate::translation::command::{Command, Mode};
use crate::translation::keys::KeyRing;
use crate::translation::languages::{offer, remember};
use crate::translation::menu::{self, About, Choice, Place};
use crate::translation::plan::Planner;
use crate::translation::status::{Action, Status};

impl Session {
    pub(super) fn perform(&mut self, around: &mut Around<'_>, command: Command) -> Result<()> {
        let easel = around.easel;
        match command {
            Command::Show(mode) => self.show(around, mode),
            Command::CopyPicture => self.take(easel, Way::Copy).map(|_| ()),
            Command::Save => self.take(easel, Way::Save).map(|_| ()),
            Command::Pin => self.take(easel, Way::Pin).map(|_| ()),
            Command::Edit => self.take(easel, Way::Edit).map(|_| ()),
            Command::CopyText => self.copy_text(easel),
            Command::Languages => self.open_languages(around),
            Command::Settings => self.open_settings(easel),
            Command::Menu => self.open_menu_by_key(around),
            Command::Confirm => self.confirm(easel),
            Command::StepBack => self.step_back(easel),
            Command::Close => {
                self.deeds.push(Deed::Close);
                Ok(())
            }
            Command::Walk { is_forward } => self.walk(easel, is_forward),
            Command::Move(dx, dy) => self.move_by(easel, dx, dy),
        }
    }

    pub(super) fn press_button(&mut self, around: &mut Around<'_>, button: Button) -> Result<()> {
        // Whoever uses the bar goes on with the keyboard over here, unless there is something to type.
        if self.card.is_none() {
            self.come_forward();
        }
        let command = match button {
            Button::Action(action) => return self.act(around, action),
            Button::Mode(mode) => Command::Show(mode),
            Button::Languages => Command::Languages,
            Button::CopyText => Command::CopyText,
            Button::Save => Command::Save,
            Button::Pin => Command::Pin,
            Button::Edit => Command::Edit,
            Button::Settings => Command::Settings,
            Button::Close => Command::Close,
            Button::CopyPicture => Command::CopyPicture,
        };
        self.perform(around, command)
    }

    /// Does something about what is in the way.
    fn act(&mut self, around: &mut Around<'_>, action: Action) -> Result<()> {
        match action {
            Action::Settings => return self.open_settings(around.easel),
            Action::Stay => {
                self.work.stay();
                // There is nothing to see, and there will be nothing.
                if !self.work.has_words() {
                    self.deeds.push(Deed::Close);
                }
            }
            Action::Cover | Action::Retry => {
                let plan = self.plan(around.settings);
                if action == Action::Cover {
                    self.work.cover(&mut self.bench, plan);
                } else {
                    self.work.retry(&mut self.bench, plan);
                }
            }
        }
        Ok(())
    }

    // MARK: Taking it along

    /// False when there is nothing yet.
    fn take(&mut self, easel: &Easel, way: Way) -> Result<bool> {
        if !self.work.has_words() {
            return Ok(false);
        }
        self.deeds.push(Deed::Take(way));
        match way {
            Way::Copy => self.say_done(easel, Button::CopyPicture)?,
            Way::Save => self.say_done(easel, Button::Save)?,
            // The picture is going to be somewhere else.
            Way::Pin | Way::Edit => {}
        }
        Ok(true)
    }

    fn copy_text(&mut self, easel: &Easel) -> Result<()> {
        let text = self.work.text();
        if text.is_empty() {
            return Ok(());
        }
        self.deeds.push(Deed::CopyText(text));
        self.stage.announce(texts::READ_COPIED.get());
        self.say_done(easel, Button::CopyText)
    }

    /// Opens the block that Tab has reached, or takes the picture along and is done.
    fn confirm(&mut self, easel: &Easel) -> Result<()> {
        if let Some(id) = self.focused.filter(|_| self.is_walking) {
            return self.open_card(easel, id);
        }
        if self.take(easel, Way::Copy)? {
            self.deeds.push(Deed::Close);
        }
        Ok(())
    }

    /// The card first, then the original next to the translation, and then everything.
    fn step_back(&mut self, easel: &Easel) -> Result<()> {
        if self.card.is_some() {
            return self.close_card(easel, false);
        }
        // This is about leaving, and not about what somebody likes to see.
        if self.mode == Mode::Both {
            return self.change(easel, Mode::Translation);
        }
        self.deeds.push(Deed::Close);
        Ok(())
    }

    // MARK: The settings

    fn open_settings(&mut self, easel: &Easel) -> Result<()> {
        self.close_card(easel, true)?;
        // The translation lies above everything, and would lie above the settings as well.
        self.stage.raise(false);
        self.bar.raise(false);
        self.absence = Some(Absence {
            has_reason: matches!(self.work.status(), Status::Notice(_)),
            has_left: !self.stage.has_keyboard(),
        });
        self.deeds.push(Deed::OpenSettings);
        Ok(())
    }

    /// The keyboard has come, or has gone to somebody else.
    pub fn take_note_of_keyboard(&mut self, around: &mut Around<'_>, is_here: bool) -> Result<()> {
        if !is_here {
            if let Some(absence) = &mut self.absence {
                absence.has_left = true;
            }
            // Nobody would tell that Alt was let go.
            return self.peek(false);
        }
        if self.absence.is_some_and(|absence| absence.has_left) { self.come_back(around) } else { Ok(()) }
    }

    /// The user is done with the settings. If something was missing, it may be there by now.
    pub fn come_back(&mut self, around: &mut Around<'_>) -> Result<()> {
        let Some(absence) = self.absence.take() else { return Ok(()) };
        self.stage.raise(true);
        self.bar.raise(true);
        if absence.has_reason && matches!(self.work.status(), Status::Notice(_)) {
            return self.start(around);
        }
        Ok(())
    }

    // MARK: Menus

    /// `block` is the one that the menu is about.
    fn about<'a>(&'a self, settings: &Settings, block: Option<u32>) -> About<'a> {
        let planner = Planner { settings, user: &self.user, keys: &KeyRing };
        let recent = settings.get(&key::TRANSLATE_RECENT);
        About {
            mode: self.mode,
            actions: self.work.status().actions(),
            has_picture: self.work.has_words(),
            has_text: !self.work.blocks().is_empty(),
            block: block.map(|id| (self.work.translated(id).is_some(), self.work.is_restored(id))),
            target: self.work.target().unwrap_or(&self.target),
            languages: offer(&recent, &planner.target(), &planner.second()),
            idle: self.work.idle_helper(),
        }
    }

    fn open_languages(&mut self, around: &mut Around<'_>) -> Result<()> {
        self.bar.hush()?;
        let (button, bar) = (self.bar.place_of(Button::Languages), self.bar.place());
        let place = Place::Beside { button, bar, is_below: self.bar.is_below() };
        let lines = self.about(around.settings, None).languages();
        let choice = menu::ask(self.stage.window(), lines, place);
        self.choose(around, choice, None)
    }

    /// Everything there is to do, with a block and with all of it.
    pub(super) fn open_menu(&mut self, around: &mut Around<'_>, block: Option<u32>, at: Point) -> Result<()> {
        self.hush()?;
        let lines = self.about(around.settings, block).everything();
        let choice = menu::ask(self.stage.window(), lines, Place::At(at));
        self.choose(around, choice, block)
    }

    /// It belongs to the block that the keyboard has reached.
    fn open_menu_by_key(&mut self, around: &mut Around<'_>) -> Result<()> {
        let block = self.focused.filter(|_| self.is_walking);
        let area = block.and_then(|id| self.area_of(id)).unwrap_or(self.place);
        self.open_menu(around, block, Point::new(area.left, area.bottom))
    }

    fn choose(&mut self, around: &mut Around<'_>, choice: Option<Choice>, block: Option<u32>) -> Result<()> {
        match (choice, block) {
            (Some(Choice::Command(command)), _) => return self.perform(around, command),
            (Some(Choice::Action(action)), _) => return self.act(around, action),
            (Some(Choice::Language(tag)), _) => self.translate_into(around, &tag),
            (Some(Choice::Refine), _) => {
                let plan = self.plan(around.settings);
                self.work.refine(&mut self.bench, plan);
            }
            (Some(Choice::Open), Some(id)) => return self.open_card(around.easel, id),
            (Some(Choice::CopyBlock), Some(id)) => {
                let words = self.work.block(id).map(|block| self.work.words_for(block).to_owned());
                self.deeds.extend(words.map(Deed::CopyAndTell));
            }
            (Some(Choice::Restore(is_restored)), Some(id)) => self.work.restore(id, is_restored),
            _ => {}
        }
        Ok(())
    }

    /// This picture goes into another language, which is on top of the menu from now on.
    fn translate_into(&mut self, around: &mut Around<'_>, tag: &str) {
        if is_same(tag, self.work.target().unwrap_or(&self.target)) {
            return;
        }
        let recent = remember(&around.settings.get(&key::TRANSLATE_RECENT), tag);
        around.settings.set(&key::TRANSLATE_RECENT, recent);
        self.deeds.push(Deed::Change(key::TRANSLATE_RECENT.name));
        let plan = self.plan(around.settings);
        self.work.translate_into(&mut self.bench, tag, plan);
    }
}
