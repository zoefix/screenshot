//! DSH (DeepSeek Harness), through the Agent Client Protocol. It hands over an answer only once it is complete.

mod home;

use std::path::PathBuf;
use std::time::Duration;

use serde_json::json;

use crate::acp::{Acp, Menu, gone};
use crate::models::Shelf;
use crate::patience::Patience;
use crate::process::{Child, private};
use crate::session::Voice;
use crate::{Assistant, Effort, End, Kind, Model, Pick, Question, Session, Setup, Stop, Trouble};
use home::Home;

/// A whole program has to get up first, on a computer that may be busy.
const WAKING: Duration = Duration::from_secs(60);
/// Its groups of models: the one that comes with the account, and the one that is billed by use.
const ACCOUNT: &str = "deepseek-account";
const BILLED: &str = "deepseek-official";
/// In the place of a model until one was chosen. See `parts.yml`.
const NONE: &str = "none";

pub(crate) struct Dsh {
    setup: Setup,
    program: PathBuf,
    /// Dropped before the folder, so that the folder goes once the process is gone.
    acp: Option<Acp>,
    home: Option<Home>,
    menu: Menu,
    using: Option<Pick>,
}

impl Voice for Dsh {
    fn new(setup: Setup, program: PathBuf) -> Self {
        Self { setup, program, acp: None, home: None, menu: Menu::default(), using: None }
    }

    fn start(&mut self, stop: &Stop) -> Result<Shelf, Trouble> {
        let failed = |_| Trouble::new(Kind::Other, "dsh.start");
        let room = self.setup.room();
        private(&room).map_err(failed)?;
        let home = Home::make(self.setup.work.join("dsh")).map_err(failed)?;
        let (program, args) = home.command(&self.program).map_err(failed)?;
        let surroundings = home.surroundings(&self.program, screenshot_translate::INSTRUCTIONS);
        let child = Child::start(&program, &args, surroundings, &room).map_err(failed)?;
        let (mut acp, _) = Acp::hello(Assistant::Dsh, child, WAKING, stop)?;
        let made = acp.open(json!({"cwd": room, "mcpServers": []}), stop)?;
        self.menu = Menu::read(&made).ok_or_else(|| Trouble::new(Kind::Strange, "dsh.models"))?;
        self.home = Some(home);
        self.acp = Some(acp);
        // Without an account and without a key there is nothing to choose from.
        Shelf::told(Assistant::Dsh, models(&self.menu)).ok_or_else(|| Trouble::new(Kind::Login, "dsh.nobody"))
    }

    fn open(&mut self, stop: &Stop) -> Result<(), Trouble> {
        let shelf = self.start(stop)?;
        let Some(acp) = &mut self.acp else { return Err(gone(Assistant::Dsh)) };
        let using = shelf.pick(self.setup.pick.as_ref())?;
        let offer = self.menu.offers.iter().find(|offer| id(&offer.value).as_deref() == Some(using.model()));
        let value = offer.map(|offer| offer.value.clone()).ok_or_else(|| Trouble::new(Kind::Gone, "dsh.model"))?;
        acp.choose(&mut self.menu, &value, using.effort(), stop)?;
        self.using = Some(using);
        Ok(())
    }
}

impl Session for Dsh {
    fn ask(&mut self, question: &Question, stop: &Stop, hear: &mut dyn FnMut(&str)) -> Result<End, Trouble> {
        let patience = patience(self.using.as_ref().and_then(Pick::effort));
        let Some(acp) = &mut self.acp else { return Err(gone(Assistant::Dsh)) };
        acp.turn(question, patience, stop, hear)
    }

    fn using(&self) -> Option<&Pick> {
        self.using.as_ref()
    }

    fn sees(&self) -> bool {
        self.acp.as_ref().is_some_and(|acp| acp.sees)
    }
}

fn patience(effort: Option<Effort>) -> Patience {
    Patience::new(Assistant::Dsh, effort).in_one_piece()
}

/// What the user can choose from, their account first. It tells how hard a model thinks only for the one in use, but they
/// are all alike.
fn models(menu: &Menu) -> Vec<Model> {
    let mut all = Vec::new();
    for (group, is_paid) in [(ACCOUNT, false), (BILLED, true)] {
        for offer in menu.offers.iter().filter(|offer| offer.group.as_deref() == Some(group)) {
            let model = id(&offer.value).and_then(|id| Model::listed(&id, &offer.name, menu.efforts(), menu.now()));
            all.extend(model.map(|model| model.by(if is_paid { Assistant::Dsh.host() } else { "" }, is_paid)));
        }
    }
    all
}

/// A short name for what DSH calls `["deepseek-account","deepseek-flash"]`. Nothing for what only takes the place of a
/// model.
fn id(value: &str) -> Option<String> {
    let [whose, model]: [String; 2] = serde_json::from_str(value).ok()?;
    (model != NONE).then(|| format!("{whose}/{model}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::patience::longest;

    #[test]
    fn a_long_answer_is_not_taken_for_silence() {
        for effort in [None, Some(Effort::Off), Some(Effort::High), Some(Effort::Max)] {
            assert_eq!(patience(effort).silence(), longest(effort), "{effort:?}");
        }
    }
}
