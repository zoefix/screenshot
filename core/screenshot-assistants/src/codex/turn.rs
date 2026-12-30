//! One turn at a time. What Codex is asked in the middle of a turn it adds to that turn. So nothing is asked before the
//! last one has really ended, and only what carries a turn's own number belongs to it.

use std::time::Duration;

use serde_json::{Value, json};

use super::bounds::HARMLESS;
use super::{Codex, gone, signed_in, trouble};
use crate::patience::{Patience, TICK, Wait};
use crate::process::{Fault, Next, Rpc};
use crate::{Assistant, End, Kind, Pick, Question, Stop, Trouble};

/// The turn that is running.
#[derive(Default)]
struct Turn {
    /// Codex tells it in its answer, or with the first thing that happens.
    number: Option<String>,
    /// What happened before that.
    early: Vec<Value>,
    speaking: String,
    muted: String,
}

/// Which turn something belongs to.
pub(super) fn number(note: &Value) -> Option<&str> {
    note["params"]["turnId"].as_str().or(note["params"]["turn"]["id"].as_str())
}

/// It got hold of a tool after all, in whatever turn.
pub(super) fn tool(note: &Value) -> Option<Trouble> {
    let is_item = note["method"].as_str().is_some_and(|method| method.starts_with("item/"));
    let kind = note["params"]["item"]["type"].as_str().filter(|kind| is_item && !HARMLESS.contains(kind))?;
    Some(Trouble::new(Kind::Other, &format!("codex.tool.{kind}")))
}

/// Without its number it has to wait until Codex has told it.
fn interrupt(rpc: &mut Rpc, thread: &str, turn: &Turn) {
    if let Some(number) = &turn.number {
        rpc.send("turn/interrupt", json!({"threadId": thread, "turnId": number}));
    }
}

impl Codex {
    /// From the question to the real end of the answer. If that does not come in time, the process goes.
    pub(super) fn turn(
        &mut self,
        question: &Question,
        stop: &Stop,
        hear: &mut dyn FnMut(&str),
    ) -> Result<End, Trouble> {
        self.take_in(Duration::ZERO)?;
        // The first one would call up a skill of the user's, and the other one a plugin.
        let mut input = vec![json!({"type": "text", "text": question.without(&['$', '@'])})];
        if let Some(picture) = &question.picture {
            let url = format!("data:{};base64,{}", picture.media_type, picture.base64);
            input.insert(0, json!({"type": "image", "url": url}));
        }
        let wish = json!({"threadId": self.thread, "input": input, "outputSchema": screenshot_translate::schema()});
        let mut patience = Patience::new(Assistant::Codex, self.using.as_ref().and_then(Pick::effort));
        let Some(rpc) = &mut self.rpc else { return Err(gone()) };
        let asked = rpc.send("turn/start", wish);
        let mut turn = Turn::default();
        loop {
            let mut notes = Vec::new();
            match rpc.next(TICK) {
                Next::Answer(id, answer) if id == asked => {
                    let answer = answer.map_err(|error| rpc.trouble(Fault::Refused(error), "codex.turn"))?;
                    let number = answer["turn"]["id"].as_str();
                    let number = number.ok_or_else(|| Trouble::new(Kind::Old, "codex.number"))?;
                    if self.over.contains(number) {
                        return Err(Trouble::new(Kind::Gone, "codex.same"));
                    }
                    turn.number = Some(number.into());
                    notes.append(&mut turn.early);
                    if patience.is_stopping() {
                        interrupt(rpc, &self.thread, &turn);
                    }
                }
                Next::Answer(id, answer) if Some(id) == self.asked_account => {
                    self.asked_account = None;
                    signed_in(&answer)?;
                }
                Next::Note(note) => {
                    if let Some(trouble) = tool(&note) {
                        return Err(trouble);
                    }
                    if note["params"]["threadId"].as_str() == Some(&self.thread) {
                        notes.push(note);
                    }
                }
                Next::Refused => return Err(Trouble::new(Kind::Other, "codex.asked")),
                Next::Ended => return Err(rpc.trouble(Fault::Ended, "codex.turn")),
                _ => {}
            }
            for note in notes {
                patience.sign();
                let Some(whose) = number(&note) else { continue };
                if turn.number.is_none() {
                    turn.early.push(note);
                    continue;
                }
                if turn.number.as_deref() == Some(whose)
                    && let Some(end) = turn.take(&note, &mut patience, hear)?
                {
                    self.over.insert(whose.into());
                    return Ok(end);
                }
            }
            match patience.check(stop) {
                Wait::On => {}
                Wait::AskToStop => interrupt(rpc, &self.thread, &turn),
                Wait::GiveUp => {
                    self.rpc = None;
                    return Ok(End::Stopped);
                }
                Wait::Over(trouble) => return Err(trouble),
            }
        }
    }
}

impl Turn {
    /// One thing that happened in it. Tells how it ended, once it has.
    fn take(
        &mut self,
        note: &Value,
        patience: &mut Patience,
        hear: &mut dyn FnMut(&str),
    ) -> Result<Option<End>, Trouble> {
        let params = &note["params"];
        match note["method"].as_str().unwrap_or_default() {
            "item/started" => {
                patience.heard();
                if params["item"]["phase"] == "commentary" {
                    self.muted = params["item"]["id"].as_str().unwrap_or_default().into();
                }
            }
            "item/agentMessage/delta" => {
                patience.heard();
                let id = params["itemId"].as_str().unwrap_or_default();
                if id == self.muted || patience.is_stopping() {
                    return Ok(None);
                }
                if self.speaking != id {
                    if !self.speaking.is_empty() {
                        hear("\n");
                    }
                    self.speaking = id.into();
                }
                hear(params["delta"].as_str().unwrap_or_default());
            }
            "error" => {
                let trouble = trouble(&params["error"]);
                match trouble.kind {
                    Kind::Offline => patience.lost(),
                    Kind::Login | Kind::Limit => return Err(trouble),
                    // It tries again by itself, and `turn/completed` has the last word.
                    _ => {}
                }
            }
            "turn/completed" => {
                return match params["turn"]["status"].as_str() {
                    Some("completed") => Ok(Some(End::Finished)),
                    Some("interrupted") => Ok(Some(End::Stopped)),
                    _ => Err(trouble(&params["turn"]["error"])),
                };
            }
            _ => {}
        }
        Ok(None)
    }
}
