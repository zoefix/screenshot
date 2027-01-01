//! What the settings need about models and assistants. Only this program gets to the keys, and only it starts others.

use std::fmt;
use std::thread;

use screenshot_settings::{KeyAction, ToStudio};
use screenshot_translation::{Answer, ModelAccess, ModelCheck, ModelProblem, Said, Translator};
use serde_json::Value;
use windows::core::Result;

use super::App;
use crate::translation::{KeyRing, Verdict, failed, look, obey, read};

/// Somebody waits to hear whether a service can be reached. It ends with this.
pub struct Trial {
    /// The number that the settings have given it.
    id: u32,
    /// There is a key for the address, whichever is tried.
    is_kept: bool,
    _translator: Translator,
}

impl fmt::Debug for Trial {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Trial").field("id", &self.id).finish_non_exhaustive()
    }
}

impl App {
    /// Does something with the key of a service. The answer has the same number.
    pub(super) fn use_model_key(&mut self, id: u32, action: KeyAction, access: Value) {
        let Some(access) = read(access) else {
            let check = (action == KeyAction::Check).then(|| failed(ModelProblem::BadAddress));
            return self.tell_of_key(id, false, check);
        };
        if action == KeyAction::Check {
            // Nobody waits for the one before any more.
            self.trial = None;
        }
        match obey(&KeyRing, action, access) {
            Verdict::Known { is_kept, check } => self.tell_of_key(id, is_kept, check),
            Verdict::Ask { is_kept, access } => self.try_service(id, is_kept, *access),
        }
    }

    fn try_service(&mut self, id: u32, is_kept: bool, access: ModelAccess) {
        let mail = self.mail.0.clone();
        match Translator::start(move |said| mail.run(move |app| app.hear_trial(id, said))) {
            Ok(translator) => {
                translator.check(access);
                self.trial = Some(Trial { id, is_kept, _translator: translator });
            }
            Err(error) => {
                self.report.note("no-reader", &error.kind().to_string());
                self.tell_of_key(id, is_kept, Some(failed(ModelProblem::NoAnswer)));
            }
        }
    }

    fn hear_trial(&mut self, id: u32, said: Said) -> Result<()> {
        let check = match said {
            Some((Answer::Checked { check, .. }, _)) => check,
            // The work goes on.
            Some((Answer::Busy { .. }, _)) => return Ok(()),
            _ => failed(ModelProblem::NoAnswer),
        };
        if let Some(trial) = self.trial.take_if(|trial| trial.id == id) {
            self.tell_of_key(id, trial.is_kept, Some(check));
        }
        Ok(())
    }

    fn tell_of_key(&self, id: u32, is_kept: bool, check: Option<ModelCheck>) {
        let check = check.and_then(|check| serde_json::to_value(check).ok());
        self.answer(ToStudio::ModelKey { id, is_kept, check });
    }

    /// Looks which assistants there are, which takes a while.
    pub(super) fn look_at_assistants(&self) {
        let mail = self.mail.0.clone();
        thread::spawn(move || {
            let reports = look().iter().filter_map(|report| serde_json::to_value(report).ok()).collect();
            mail.run(move |app| {
                app.answer(ToStudio::Assistants { reports });
                Ok(())
            });
        });
    }
}
