//! Codex, through the service that its own editor extensions use (`codex app-server`).

mod bounds;
mod turn;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use crate::models::{Shelf, USUAL};
use crate::patience::TICK;
use crate::process::{Child, Dialect, Fault, Next, Rpc, private, with_path};
use crate::session::Voice;
use crate::trouble::by_words;
use crate::{Assistant, Effort, End, Kind, Model, Pick, Question, Session, Setup, Stop, Trouble};
use bounds::{BOUNDS, PROCESS, PROVIDER, is_alone, is_harmless, is_toolless, settings};

const START: Duration = Duration::from_secs(20);
/// Where it writes down what it does and hears. Without this that is in the home of the user.
const LOG_DIR: &str = "--log-dir";

pub(crate) struct Codex {
    setup: Setup,
    program: PathBuf,
    rpc: Option<Rpc>,
    thread: String,
    shelf: Shelf,
    using: Option<Pick>,
    /// The answer takes seconds, so nobody waits for it before the first question.
    asked_account: Option<u64>,
    /// The turns that have ended.
    over: HashSet<String>,
}

impl Voice for Codex {
    fn new(setup: Setup, program: PathBuf) -> Self {
        let shelf = Shelf::guessed(setup.assistant);
        let (thread, over) = Default::default();
        Self { setup, program, rpc: None, thread, shelf, using: None, asked_account: None, over }
    }

    fn start(&mut self, stop: &Stop) -> Result<Shelf, Trouble> {
        self.begin(stop)?;
        self.account(stop)?;
        Ok(self.shelf.clone())
    }

    fn open(&mut self, stop: &Stop) -> Result<(), Trouble> {
        self.begin(stop)?;
        self.converse(stop)
    }
}

impl Session for Codex {
    fn ask(&mut self, question: &Question, stop: &Stop, hear: &mut dyn FnMut(&str)) -> Result<End, Trouble> {
        self.turn(question, stop, hear)
    }

    fn using(&self) -> Option<&Pick> {
        self.using.as_ref()
    }

    fn sees(&self) -> bool {
        self.using.as_ref().is_some_and(|pick| self.shelf.sees(pick))
    }
}

impl Codex {
    /// Starts the process, and finds out which models there are.
    fn begin(&mut self, stop: &Stop) -> Result<(), Trouble> {
        let mut rpc = start(&self.program, &self.setup, stop)?;
        let list = rpc.call("model/list", json!({"limit": 100}), START, stop).ok();
        self.shelf = list.and_then(|list| shelf(&list)).unwrap_or_else(|| Shelf::guessed(Assistant::Codex));
        self.asked_account = Some(rpc.send("account/read", json!({})));
        self.rpc = Some(rpc);
        Ok(())
    }

    fn converse(&mut self, stop: &Stop) -> Result<(), Trouble> {
        let using = self.shelf.pick(self.setup.pick.as_ref())?;
        let Some(rpc) = &mut self.rpc else { return Err(gone()) };
        let wish = json!({
            "isolatedDynamicTools": true,
            "dynamicTools": [],
            "environments": [],
            "cwd": self.setup.room(),
            "approvalPolicy": "never",
            "sandbox": "read-only",
            "ephemeral": true,
            "modelProvider": PROVIDER,
            "model": using.model(),
            "baseInstructions": screenshot_translate::INSTRUCTIONS,
            "developerInstructions": BOUNDS,
            "config": settings(using.effort()),
        });
        let made = rpc.call("thread/start", wish, START, stop).map_err(|fault| {
            let is_unknown = matches!(fault, Fault::Refused(_));
            let trouble = rpc.trouble(fault, "codex.thread");
            if is_unknown && trouble.kind == Kind::Other { Trouble { kind: Kind::Old, ..trouble } } else { trouble }
        })?;
        // A version that does not know the word may pass over it in silence, and then it would hold the user's tools.
        if made["isolatedDynamicTools"] != true {
            return Err(Trouble::new(Kind::Old, "codex.old"));
        }
        if !(is_harmless(&made) && is_alone(&made) && is_toolless(rpc, &made["thread"]["id"], stop)) {
            return Err(Trouble::new(Kind::Other, "codex.unsafe"));
        }
        self.thread = made["thread"]["id"].as_str().unwrap_or_default().to_owned();
        self.using = Some(using);
        Ok(())
    }

    /// Waits until it is known whether somebody is signed in.
    fn account(&mut self, stop: &Stop) -> Result<(), Trouble> {
        let until = Instant::now() + START;
        while self.asked_account.is_some() && Instant::now() < until && !stop.asked() {
            self.take_in(TICK)?;
        }
        Ok(())
    }

    /// Takes in what has arrived since the last turn.
    fn take_in(&mut self, wait: Duration) -> Result<(), Trouble> {
        let Some(rpc) = &mut self.rpc else { return Err(gone()) };
        loop {
            match rpc.next(wait) {
                Next::Nothing => return Ok(()),
                Next::Ended => return Err(rpc.trouble(Fault::Ended, "codex.idle")),
                Next::Answer(id, answer) if Some(id) == self.asked_account => {
                    self.asked_account = None;
                    signed_in(&answer)?;
                }
                Next::Note(note) => {
                    if let Some(trouble) = turn::tool(&note) {
                        return Err(trouble);
                    }
                    let is_ours = note["params"]["threadId"].as_str() == Some(&self.thread);
                    if is_ours && turn::number(&note).is_some_and(|number| !self.over.contains(number)) {
                        // Something is going on that nobody has asked for. The next question would only be added to it.
                        return Err(Trouble::new(Kind::Gone, "codex.restless"));
                    }
                }
                _ => {}
            }
        }
    }
}

fn gone() -> Trouble {
    Trouble::new(Kind::Gone, "codex.closed")
}

fn start(program: &Path, setup: &Setup, stop: &Stop) -> Result<Rpc, Trouble> {
    let failed = |_| Trouble::new(Kind::Other, "codex.start");
    let (room, logs) = (setup.room(), setup.work.join("codex"));
    private(&room).map_err(failed)?;
    private(&logs).map_err(failed)?;
    let mut args = vec!["app-server".to_owned()];
    args.extend(PROCESS.iter().flat_map(|setting| ["-c".to_owned(), (*setting).to_owned()]));
    let own = [&args[..], &[LOG_DIR.to_owned(), logs.to_string_lossy().into_owned()]].concat();
    let run = |args: &[String], surroundings| Child::start(program, args, surroundings, &room).map_err(failed);
    let mut rpc = Rpc::new(run(&own, with_path(program))?, Dialect::Codex);
    let mut told = greet(&mut rpc, stop);
    if matches!(told, Err(Fault::Ended)) && rpc.noise().contains(LOG_DIR) {
        // An earlier version has its log beside a list of all conversations, and can only be told where both are. It
        // makes that list anew then, which may take long. So this is not for those that know better.
        let mut surroundings = with_path(program);
        surroundings.push(("CODEX_SQLITE_HOME".into(), logs.into()));
        rpc = Rpc::new(run(&args, surroundings)?, Dialect::Codex);
        told = greet(&mut rpc, stop);
    }
    match told {
        Ok(_) => {
            rpc.tell("initialized", json!({}));
            Ok(rpc)
        }
        Err(fault) => Err(rpc.trouble(fault, "codex.start")),
    }
}

fn greet(rpc: &mut Rpc, stop: &Stop) -> Result<Value, Fault> {
    let hello = json!({
        "clientInfo": {"name": "screenshot", "title": "Screenshot", "version": env!("CARGO_PKG_VERSION")},
        "capabilities": {"experimentalApi": true},
    });
    rpc.call("initialize", hello, START, stop)
}

/// If the question itself has failed, the first turn will tell.
fn signed_in(answer: &Result<Value, Value>) -> Result<(), Trouble> {
    match answer {
        Ok(about) if about["account"].is_null() && about["requiresOpenaiAuth"].as_bool() != Some(false) => {
            Err(Trouble::new(Kind::Login, "codex.account"))
        }
        _ => Ok(()),
    }
}

/// `None` if there is nothing in it.
fn shelf(list: &Value) -> Option<Shelf> {
    let all = list["data"].as_array().into_iter().flatten().filter(|model| model["hidden"] != true);
    let model = |model: &Value| {
        let id = model["model"].as_str().or(model["id"].as_str())?;
        let named = |effort: &Value| Effort::named(effort["reasoningEffort"].as_str()?);
        let efforts: Vec<_> =
            model["supportedReasoningEfforts"].as_array().into_iter().flatten().filter_map(named).collect();
        // Without one, what the user has set for their own work would count.
        let own = model["defaultReasoningEffort"].as_str().and_then(Effort::named);
        let own = own.filter(|effort| efforts.contains(effort)).or(USUAL.among(&efforts));
        let sees = model["inputModalities"].as_array().is_some_and(|all| all.iter().any(|kind| kind == "image"));
        Some(Model::listed(id, model["displayName"].as_str().unwrap_or_default(), efforts, own)?.seeing(sees))
    };
    Shelf::told(Assistant::Codex, all.filter_map(model))
}

fn trouble(error: &Value) -> Trouble {
    let info = &error["codexErrorInfo"];
    let name = info.as_str().or_else(|| info.as_object()?.keys().next().map(String::as_str)).unwrap_or("unknown");
    let status = info[name]["httpStatusCode"].as_u64();
    let words = || {
        let parts = [&error["message"], &error["additionalDetails"]];
        by_words(&parts.map(|part| part.as_str().unwrap_or_default()).join(" "))
    };
    let kind = match (name, status) {
        ("unauthorized", _) | (_, Some(401)) => Kind::Login,
        ("rateLimitExceeded" | "serverOverloaded" | "flexUnavailable" | "policyCapacityUnavailable", _) => Kind::Busy,
        ("contextWindowExceeded", _) => Kind::Gone,
        (name, _) if name.ends_with("LimitExceeded") || name == "sessionBudgetExceeded" => Kind::Limit,
        ("httpConnectionFailed" | "responseStreamConnectionFailed" | "responseStreamDisconnected", None) => {
            Kind::Offline
        }
        (_, Some(500..)) => Kind::Busy,
        (_, Some(429)) => words().unwrap_or(Kind::Busy),
        _ => words().unwrap_or(Kind::Other),
    };
    Trouble::new(kind, &format!("codex.{name}.{}", status.unwrap_or(0)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_as_codex_reports_them() {
        for (info, message, kind) in [
            (json!("usageLimitExceeded"), "", Kind::Limit),
            (json!("rateLimitExceeded"), "", Kind::Busy),
            (json!("unauthorized"), "", Kind::Login),
            (json!({"responseStreamDisconnected": {"httpStatusCode": null}}), "Reconnecting... 2/5", Kind::Offline),
            (json!({"responseStreamDisconnected": {"httpStatusCode": 401}}), "Reconnecting... 2/5", Kind::Login),
            (json!({"httpConnectionFailed": {"httpStatusCode": 503}}), "", Kind::Busy),
            (json!({"httpConnectionFailed": {"httpStatusCode": 429}}), "You've hit your usage limit", Kind::Limit),
            (json!({"responseTooManyFailedAttempts": {"httpStatusCode": 429}}), "exceeded retry limit", Kind::Busy),
            (json!("contextWindowExceeded"), "", Kind::Gone),
            (json!("cyberPolicy"), "", Kind::Other),
            (Value::Null, "", Kind::Other),
        ] {
            assert_eq!(trouble(&json!({"codexErrorInfo": info, "message": message})).kind, kind, "{info}");
        }
    }
}
