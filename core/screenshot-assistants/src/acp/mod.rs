//! What AGY, DSH and Qwen have in common: a conversation over the Agent Client Protocol.

mod menu;

use std::time::Duration;

use serde_json::{Value, json};

use crate::patience::{Patience, TICK, Wait};
use crate::process::{Child, Dialect, Fault, Next, Rpc};
use crate::{Assistant, Effort, End, Kind, Question, Stop, Trouble};
pub(crate) use menu::Menu;

/// How long it may take for anything but an answer.
pub(crate) const START: Duration = Duration::from_secs(30);

pub(crate) struct Acp {
    assistant: Assistant,
    /// Nothing once it has not listened.
    rpc: Option<Rpc>,
    session: String,
    /// Whether a picture may be part of a question.
    pub sees: bool,
    /// Finds out whether something that it tells on its own means that there will be no answer.
    pub hopeless: fn(&Value) -> Option<Kind>,
}

impl Acp {
    /// Says hello to a program that has just been started. Also returns what it says about itself.
    pub fn hello(assistant: Assistant, child: Child, wait: Duration, stop: &Stop) -> Result<(Self, Value), Trouble> {
        let mut rpc = Rpc::new(child, Dialect::Acp);
        let hello = json!({
            "protocolVersion": 1,
            "clientInfo": {"name": "screenshot", "version": env!("CARGO_PKG_VERSION")},
            "clientCapabilities": {"fs": {"readTextFile": false, "writeTextFile": false}, "terminal": false},
        });
        let about = rpc.call("initialize", hello, wait, stop);
        let about = about.map_err(|fault| rpc.trouble(fault, &code(assistant, "start")))?;
        let sees = about["agentCapabilities"]["promptCapabilities"]["image"] == true;
        Ok((Self { assistant, rpc: Some(rpc), session: String::new(), sees, hopeless: |_| None }, about))
    }

    /// Begins a conversation as wished. Also returns what it says about that.
    pub fn open(&mut self, wish: Value, stop: &Stop) -> Result<Value, Trouble> {
        let made = self.call("session/new", wish, "session", stop)?;
        self.session = made["sessionId"].as_str().unwrap_or_default().to_owned();
        Ok(made)
    }

    /// Asks for something that belongs to the conversation. `step` tells where it went wrong.
    pub fn ask(&mut self, method: &str, mut params: Value, step: &str, stop: &Stop) -> Result<Value, Trouble> {
        params["sessionId"] = self.session.as_str().into();
        self.call(method, params, step, stop)
    }

    fn call(&mut self, method: &str, params: Value, step: &str, stop: &Stop) -> Result<Value, Trouble> {
        let assistant = self.assistant;
        let Some(rpc) = &mut self.rpc else { return Err(gone(assistant)) };
        rpc.call(method, params, START, stop).map_err(|fault| rpc.trouble(fault, &code(assistant, step)))
    }

    /// Has it use this model, and think as hard as this if it can. Whatever is so already is left alone.
    pub fn choose(&mut self, menu: &mut Menu, model: &str, effort: Option<Effort>, stop: &Stop) -> Result<(), Trouble> {
        if menu.model != model {
            self.set(menu, "model", model, stop)?;
        }
        match effort.and_then(|effort| menu.word(effort)).map(str::to_owned) {
            Some(word) if menu.effort != word => self.set(menu, "reasoning_effort", &word, stop),
            _ => Ok(()),
        }
    }

    /// `to` is in its own words.
    pub fn set(&mut self, menu: &mut Menu, what: &str, to: &str, stop: &Stop) -> Result<(), Trouble> {
        let now = self.ask("session/set_config_option", json!({"configId": what, "value": to}), "model", stop)?;
        *menu = Menu::read(&now).ok_or_else(|| Trouble::new(Kind::Old, &code(self.assistant, "model")))?;
        Ok(())
    }

    /// One question, and what it says to that, as it arrives.
    pub fn turn(
        &mut self,
        question: &Question,
        mut patience: Patience,
        stop: &Stop,
        hear: &mut dyn FnMut(&str),
    ) -> Result<End, Trouble> {
        let assistant = self.assistant;
        let Some(rpc) = &mut self.rpc else { return Err(gone(assistant)) };
        while !matches!(rpc.next(Duration::ZERO), Next::Nothing | Next::Ended) {}
        let mut parts = vec![json!({"type": "text", "text": question.without(&['@'])})];
        if let Some(picture) = question.picture.as_ref().filter(|_| self.sees) {
            parts.insert(0, json!({"type": "image", "mimeType": picture.media_type, "data": picture.base64}));
        }
        let asked = rpc.send("session/prompt", json!({"sessionId": self.session, "prompt": parts}));
        loop {
            match rpc.next(TICK) {
                Next::Answer(id, answer) if id == asked => {
                    let refused = |error| rpc.trouble(Fault::Refused(error), &code(assistant, "turn"));
                    let answer = answer.map_err(refused)?;
                    let is_stopped = answer["stopReason"] == "cancelled";
                    return Ok(if is_stopped { End::Stopped } else { End::Finished });
                }
                Next::Note(note) if note["params"]["sessionId"].as_str() == Some(&self.session) => {
                    if let Some(kind) = (self.hopeless)(&note) {
                        return Err(Trouble::new(kind, &code(assistant, "hopeless")));
                    }
                    patience.sign();
                    let update = &note["params"]["update"];
                    match update["sessionUpdate"].as_str().unwrap_or_default() {
                        "agent_message_chunk" if !patience.is_stopping() => {
                            hear(update["content"]["text"].as_str().unwrap_or_default());
                        }
                        "tool_call" | "tool_call_update" => {
                            return Err(Trouble::new(Kind::Other, &code(assistant, "tool")));
                        }
                        _ => {}
                    }
                }
                Next::Refused => return Err(Trouble::new(Kind::Other, &code(assistant, "asked"))),
                Next::Ended => return Err(rpc.trouble(Fault::Ended, &code(assistant, "turn"))),
                _ => {}
            }
            match patience.check(stop) {
                Wait::On => {}
                Wait::AskToStop => rpc.tell("session/cancel", json!({"sessionId": self.session})),
                Wait::GiveUp => {
                    self.rpc = None;
                    return Ok(End::Stopped);
                }
                Wait::Over(trouble) => return Err(trouble),
            }
        }
    }

    pub fn is_alive(&mut self) -> bool {
        !self.session.is_empty() && self.rpc.as_mut().is_some_and(Rpc::is_alive)
    }
}

pub(crate) fn gone(assistant: Assistant) -> Trouble {
    Trouble::new(Kind::Gone, &code(assistant, "closed"))
}

fn code(assistant: Assistant, step: &str) -> String {
    format!("{}.{step}", assistant.command())
}

/// Whether it is at least of this version. One that does not say of which it is counts as an old one.
pub(crate) fn is_since(about: &Value, least: [u32; 3]) -> bool {
    let version = about["agentInfo"]["version"].as_str().unwrap_or_default();
    let mut parts = version.split(['.', '-', '+']).map_while(|part| part.parse::<u32>().ok());
    let Some(first) = parts.next() else { return false };
    [first, parts.next().unwrap_or(0), parts.next().unwrap_or(0)] >= least
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_in_their_order() {
        let is_new = |version: Value| is_since(&json!({"agentInfo": {"version": version}}), [1, 5, 30]);
        assert_eq!(["1.5.30", "1.5.31-rc.1", "1.6", "2", "1.10.0+x"].map(|version| is_new(json!(version))), [true; 5]);
        assert_eq!(["1.5.29", "1.5", "1.5.x", "0.31.0", "", "new"].map(|version| is_new(json!(version))), [false; 6]);
        assert!(!is_new(json!(2)) && !is_since(&json!({}), [0, 0, 0]));
    }
}
