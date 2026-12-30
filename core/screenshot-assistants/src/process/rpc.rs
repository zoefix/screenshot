use std::collections::VecDeque;
use std::time::{Duration, Instant};

use serde_json::{Value, json};

use super::child::{Child, Got};
use crate::patience::TICK;
use crate::trouble::by_words;
use crate::{Kind, Stop, Trouble};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Dialect {
    /// Codex: JSON-RPC without the version field.
    Codex,
    /// The Agent Client Protocol.
    Acp,
}

/// Questions and answers over the input and the output of an assistant.
#[derive(Debug)]
pub(crate) struct Rpc {
    child: Child,
    dialect: Dialect,
    last: u64,
    early: VecDeque<Next>,
}

#[derive(Debug)]
pub(crate) enum Next {
    /// Something that the assistant tells on its own.
    Note(Value),
    Answer(u64, Result<Value, Value>),
    /// It wanted to be allowed something, and was refused.
    Refused,
    Nothing,
    Ended,
}

pub(crate) enum Fault {
    Refused(Value),
    Ended,
    Late,
    Stopped,
}

impl Rpc {
    pub fn new(child: Child, dialect: Dialect) -> Self {
        Self { child, dialect, last: 0, early: VecDeque::new() }
    }

    pub fn send(&mut self, method: &str, params: Value) -> u64 {
        self.last += 1;
        self.post(json!({"id": self.last, "method": method, "params": params}));
        self.last
    }

    pub fn tell(&self, method: &str, params: Value) {
        self.post(json!({"method": method, "params": params}));
    }

    fn post(&self, mut message: Value) {
        if self.dialect == Dialect::Acp {
            message["jsonrpc"] = "2.0".into();
        }
        self.child.send(&message);
    }

    /// Asks and waits. Whatever else arrives in between is kept for `next`.
    pub fn call(&mut self, method: &str, params: Value, wait: Duration, stop: &Stop) -> Result<Value, Fault> {
        let asked = self.send(method, params);
        let until = Instant::now() + wait;
        while Instant::now() < until {
            if stop.asked() {
                return Err(Fault::Stopped);
            }
            match self.pull(TICK) {
                Next::Answer(id, answer) if id == asked => return answer.map_err(Fault::Refused),
                Next::Ended => return Err(Fault::Ended),
                Next::Nothing => {}
                other => self.early.push_back(other),
            }
        }
        Err(Fault::Late)
    }

    pub fn next(&mut self, wait: Duration) -> Next {
        self.early.pop_front().unwrap_or_else(|| self.pull(wait))
    }

    fn pull(&mut self, wait: Duration) -> Next {
        let mut message = match self.child.next(wait) {
            Got::Message(message) => message,
            Got::Nothing => return Next::Nothing,
            Got::Ended => return Next::Ended,
        };
        match (message.get("method").and_then(Value::as_str), message.get("id")) {
            (Some(method), Some(id)) => {
                let mut no = refusal(self.dialect, method);
                no["id"] = id.clone();
                self.post(no);
                Next::Refused
            }
            (Some(_), None) => Next::Note(message),
            (None, Some(id)) => {
                let id = id.as_u64().unwrap_or(0);
                let is_fine = message["error"].is_null();
                Next::Answer(id, if is_fine { Ok(message["result"].take()) } else { Err(message["error"].take()) })
            }
            (None, None) => Next::Nothing,
        }
    }

    pub fn is_alive(&mut self) -> bool {
        self.child.is_alive()
    }

    /// See `Child::noise`.
    pub fn noise(&self) -> String {
        self.child.noise()
    }

    /// Turns a failed `call` into something to tell the user. `step` says where it happened.
    pub fn trouble(&mut self, fault: Fault, step: &str) -> Trouble {
        match fault {
            Fault::Refused(error) => {
                let code = error["code"].as_i64().unwrap_or(0);
                // Qwen only says that there was an error, and what it was next to that.
                let words = [&error["message"], &error["data"]["details"]];
                let words = words.map(|words| words.as_str().unwrap_or_default()).join("\n");
                let kind = if code == -32000 { Kind::Login } else { by_words(&words).unwrap_or(Kind::Other) };
                Trouble::new(kind, &format!("{step}.{code}"))
            }
            Fault::Ended => {
                // Its error output may mention many things. Only these are worth more than another try.
                let known = |kind: &Kind| matches!(kind, Kind::Login | Kind::Limit | Kind::Strange);
                let kind = by_words(&self.child.noise()).filter(known).unwrap_or(Kind::Gone);
                let code = self.child.code().map_or("signal".into(), |code| code.to_string());
                Trouble::new(kind, &format!("{step}.ended.{code}"))
            }
            Fault::Late => Trouble::new(Kind::Slow, &format!("{step}.late")),
            Fault::Stopped => Trouble::new(Kind::Gone, "stopped"),
        }
    }
}

/// It has no business doing anything on this computer, whatever it would like to do.
fn refusal(dialect: Dialect, method: &str) -> Value {
    match (dialect, method) {
        (Dialect::Acp, "session/request_permission") => json!({"result": {"outcome": {"outcome": "cancelled"}}}),
        (Dialect::Codex, "item/commandExecution/requestApproval" | "item/fileChange/requestApproval") => {
            json!({"result": {"decision": "cancel"}})
        }
        (Dialect::Codex, "mcpServer/elicitation/request") => json!({"result": {"action": "decline", "content": null}}),
        _ => json!({"error": {"code": -32601, "message": "not available"}}),
    }
}
