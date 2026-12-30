//! Qwen Code, through the Agent Client Protocol (`qwen --acp`).

mod home;
mod names;
mod signs;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use serde_json::json;

use crate::acp::{Acp, Menu, gone};
use crate::models::Shelf;
use crate::patience::Patience;
use crate::process::{Child, private, with_path};
use crate::session::Voice;
use crate::{Assistant, End, Kind, Pick, Question, Session, Setup, Stop, Trouble};
use home::Home;
use names::Names;

/// A whole program has to get up first, on a computer that may be busy.
const WAKING: Duration = Duration::from_secs(60);
/// Some people have a hundred models. How hard those can think that it takes longer to ask for is left open.
const LOOK: Duration = Duration::from_secs(8);

pub(crate) struct Qwen {
    setup: Setup,
    program: PathBuf,
    /// Dropped before the folder, so that the folder goes once the process is gone.
    acp: Option<Acp>,
    home: Option<Home>,
    menu: Menu,
    names: Names,
    using: Option<Pick>,
}

impl Voice for Qwen {
    fn new(setup: Setup, program: PathBuf) -> Self {
        let (menu, names) = (Menu::default(), Names::default());
        Self { setup, program, acp: None, home: None, menu, names, using: None }
    }

    /// Also finds out how hard each of the models can think.
    fn start(&mut self, stop: &Stop) -> Result<Shelf, Trouble> {
        self.begin(stop)?;
        let began = Instant::now();
        for value in self.names.values() {
            if began.elapsed() > LOOK || stop.asked() {
                break;
            }
            let Some(acp) = &mut self.acp else { return Err(gone(Assistant::Qwen)) };
            // It tells that only for the one in use. Changing over asks none of them anything.
            match acp.choose(&mut self.menu, &value, None, stop) {
                Ok(()) => self.names.learn(&self.menu),
                Err(_) if acp.is_alive() => self.names.drop(&value),
                Err(trouble) => return Err(trouble),
            }
        }
        self.shelf()
    }

    fn open(&mut self, stop: &Stop) -> Result<(), Trouble> {
        self.begin(stop)?;
        let model = self.shelf()?.pick(self.setup.pick.as_ref())?;
        let (Some(value), Some(acp)) = (self.names.value(model.model()).map(str::to_owned), &mut self.acp) else {
            return Err(gone(Assistant::Qwen));
        };
        acp.choose(&mut self.menu, &value, None, stop)?;
        // Only now it tells how hard this one can think.
        self.names.learn(&self.menu);
        self.think(stop)
    }
}

impl Session for Qwen {
    fn ask(&mut self, question: &Question, stop: &Stop, hear: &mut dyn FnMut(&str)) -> Result<End, Trouble> {
        let mut patience = Patience::new(Assistant::Qwen, self.using.as_ref().and_then(Pick::effort));
        let model = self.using.as_ref().map(Pick::model).unwrap_or_default();
        if !self.names.at(model, Assistant::Qwen.host()) {
            patience = patience.elsewhere();
        }
        let Some(acp) = &mut self.acp else { return Err(gone(Assistant::Qwen)) };
        acp.turn(question, patience, stop, hear)
    }

    fn using(&self) -> Option<&Pick> {
        self.using.as_ref()
    }

    fn sees(&self) -> bool {
        self.acp.as_ref().is_some_and(|acp| acp.sees)
    }
}

impl Qwen {
    fn begin(&mut self, stop: &Stop) -> Result<(), Trouble> {
        let failed = |_| Trouble::new(Kind::Other, "qwen.start");
        let room = self.setup.room();
        private(&room).map_err(failed)?;
        let home = Home::make(self.setup.work.join("qwen"), screenshot_translate::INSTRUCTIONS).map_err(failed)?;
        let (program, args) = home.command(&self.program).map_err(failed)?;
        let surroundings = home.surroundings(with_path(&self.program));
        let child = Child::start(&program, &args, surroundings, &room).map_err(failed)?;
        let (mut acp, about) = Acp::hello(Assistant::Qwen, child, WAKING, stop)?;
        signs::known(&about)?;
        acp.hopeless = signs::hopeless;
        let made = acp.open(json!({"cwd": room, "mcpServers": []}), stop)?;
        self.menu = Menu::read(&made).ok_or_else(|| Trouble::new(Kind::Strange, "qwen.models"))?;
        self.names = Names::sort(&made, &self.menu);
        self.shelf()?;
        let mut look = |what, how, step| acp.ask(what, how, step, stop).map_err(signs::strange);
        signs::only_talks(&look("qwen/status/session/context_usage", json!({"detail": true}), "holds")?)?;
        signs::has_nothing_aside(&look("qwen/status/workspace/tools", json!({}), "tools")?)?;
        signs::nobody_listens(&look("qwen/status/session/hooks", json!({}), "hooks")?)?;
        // Not before it has told what the conversation holds: to count that, it reads the instructions once more.
        home.forget().map_err(failed)?;
        self.home = Some(home);
        self.acp = Some(acp);
        Ok(())
    }

    fn shelf(&self) -> Result<Shelf, Trouble> {
        // Who has a subscription of Qwen's own is signed in, but only in their own home. From ours there is nothing to
        // choose from.
        let is_subscription = self.menu.model.contains("qwen-subscription");
        let code = if is_subscription { "qwen.subscription" } else { "qwen.nobody" };
        Shelf::told(Assistant::Qwen, self.names.models()).ok_or_else(|| Trouble::new(Kind::Login, code))
    }

    /// As hard as was chosen.
    fn think(&mut self, stop: &Stop) -> Result<(), Trouble> {
        let using = self.shelf()?.pick(self.setup.pick.as_ref())?;
        let Some(acp) = &mut self.acp else { return Err(gone(Assistant::Qwen)) };
        let value = self.menu.model.clone();
        let mut told = acp.choose(&mut self.menu, &value, using.effort(), stop);
        if told.as_ref().is_err_and(signs::refused) {
            // Some can be told how hard to think only once they think at all.
            told = acp
                .set(&mut self.menu, "reasoning_effort", "default", stop)
                .and_then(|()| acp.choose(&mut self.menu, &value, using.effort(), stop));
        }
        self.using = match told {
            Ok(()) => Some(using),
            // And some not even then, because the user has switched it off for them. That is no reason to say nothing.
            Err(trouble) if signs::refused(&trouble) => Pick::new(using.model(), self.menu.now()),
            Err(trouble) => return Err(trouble),
        };
        Ok(())
    }
}
