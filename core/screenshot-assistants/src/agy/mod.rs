//! AGY, the command line of Antigravity, through the Agent Client Protocol (`agy acp`).

mod home;
mod names;

use std::path::PathBuf;

use serde_json::json;

use crate::acp::{Acp, START, gone, is_since};
use crate::models::Shelf;
use crate::patience::Patience;
use crate::process::{Child, basic, private};
use crate::session::Voice;
use crate::trouble::by_words;
use crate::{Assistant, End, Kind, Pick, Question, Session, Setup, Stop, Trouble};
use home::Home;
use names::Names;

const NO_MODELS: &str = "agy.models";
/// Before this one, `agy acp` passed over what its settings forbid.
const LEAST: [u32; 3] = [1, 5, 30];
/// The mode in which it asks before it does anything. By itself it does a lot without asking.
const ASKING: &str = "default";
/// How it begins when it reports what went wrong. In an answer a line never begins like this.
const COMPLAINT: &str = "\n⚠ ";

pub(crate) struct Agy {
    setup: Setup,
    program: PathBuf,
    /// Dropped before the folder, so that the folder goes once the process is gone.
    acp: Option<Acp>,
    home: Option<Home>,
    names: Names,
    using: Option<Pick>,
}

impl Voice for Agy {
    fn new(setup: Setup, program: PathBuf) -> Self {
        Self { setup, program, acp: None, home: None, names: Names::default(), using: None }
    }

    fn start(&mut self, stop: &Stop) -> Result<Shelf, Trouble> {
        match self.begin(stop) {
            // The list comes from the server, and is not always there the first time.
            Err(trouble) if trouble.code == NO_MODELS && !stop.asked() => self.begin(stop),
            result => result,
        }
    }

    fn open(&mut self, stop: &Stop) -> Result<(), Trouble> {
        let shelf = self.start(stop)?;
        let Some(acp) = &mut self.acp else { return Err(gone(Assistant::Agy)) };
        let using = shelf.pick(self.setup.pick.as_ref())?;
        let id = self.names.whole(&using).ok_or_else(|| Trouble::new(Kind::Other, "agy.model"))?;
        acp.ask("session/set_model", json!({"modelId": id}), "model", stop)?;
        self.using = Some(using);
        if let Some(home) = &self.home {
            home.shut().map_err(|_| Trouble::new(Kind::Other, "agy.folder"))?;
        }
        Ok(())
    }
}

impl Session for Agy {
    fn ask(&mut self, question: &Question, stop: &Stop, hear: &mut dyn FnMut(&str)) -> Result<End, Trouble> {
        let patience = Patience::new(Assistant::Agy, self.using.as_ref().and_then(Pick::effort));
        let Some(acp) = &mut self.acp else { return Err(gone(Assistant::Agy)) };
        // That comes the same way as an answer.
        let mut complaint = None::<String>;
        let end = acp.turn(question, patience, stop, &mut |words| {
            if words.starts_with(COMPLAINT) {
                complaint.get_or_insert_default();
            }
            match &mut complaint {
                Some(complaint) => complaint.push_str(words),
                None => hear(words),
            }
        })?;
        match complaint {
            Some(complaint) if end == End::Finished => {
                Err(Trouble::new(by_words(&complaint).unwrap_or(Kind::Other), "agy.said"))
            }
            _ => Ok(end),
        }
    }

    fn using(&self) -> Option<&Pick> {
        self.using.as_ref()
    }

    fn sees(&self) -> bool {
        self.acp.as_ref().is_some_and(|acp| acp.sees)
    }
}

impl Agy {
    fn begin(&mut self, stop: &Stop) -> Result<Shelf, Trouble> {
        (self.acp, self.home) = (None, None);
        let failed = |_| Trouble::new(Kind::Other, "agy.start");
        let room = self.setup.room();
        private(&room).map_err(failed)?;
        let home = Home::make(self.setup.work.join("agy")).map_err(failed)?;
        let (program, args) = home.command(&self.program).map_err(failed)?;
        let child = Child::start(&program, &args, home.surroundings(basic()), &room).map_err(failed)?;
        let (mut acp, about) = Acp::hello(Assistant::Agy, child, START, stop)?;
        if !is_since(&about, LEAST) {
            return Err(Trouble::new(Kind::Old, "agy.old"));
        }
        let system = json!({"antigravity": {"systemPrompt": {"append": screenshot_translate::INSTRUCTIONS}}});
        let made = acp.open(json!({"cwd": room, "mcpServers": [], "_meta": system}), stop)?;
        let modes = made["modes"]["availableModes"].as_array();
        if modes.is_some_and(|modes| modes.iter().any(|mode| mode["id"] == ASKING)) {
            acp.ask("session/set_mode", json!({"modeId": ASKING}), "mode", stop)?;
        }
        let (names, models) = Names::sort(&made["models"]);
        if models.is_empty() {
            return Err(Trouble::new(Kind::Offline, NO_MODELS));
        }
        let shelf = Shelf::told(Assistant::Agy, models).ok_or_else(|| Trouble::new(Kind::Other, "agy.model"))?;
        self.names = names;
        self.home = Some(home);
        self.acp = Some(acp);
        Ok(shelf)
    }
}
