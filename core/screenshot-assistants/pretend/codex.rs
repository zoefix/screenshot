//! Codex. Like the real one it gives every turn a number, and adds what it is asked in the middle of a turn to that turn.

use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, Instant};
use std::{env, process, thread};

use serde_json::{Value, json};

use super::Pretend;

/// Some of what the real one lists, with all that it says about them.
fn models() -> Value {
    let all = ["low", "medium", "high", "xhigh", "max", "ultra", "persistent"];
    let one = |id: &str, name: &str, steps: usize, own: &str, is_hidden: bool| {
        let efforts: Vec<_> =
            all[..steps].iter().map(|effort| json!({"reasoningEffort": effort, "description": "…"})).collect();
        json!({"id": id, "model": id, "displayName": name, "description": "…", "hidden": is_hidden,
            "supportedReasoningEfforts": efforts, "defaultReasoningEffort": own, "inputModalities": ["text", "image"]})
    };
    json!([
        one("gpt-6.3-astra", "GPT-6.3-Astra", 7, "low", false),
        one("gpt-6-sol", "GPT-6-Sol", 5, "medium", false),
        one("gpt-6-luna", "GPT-6-Luna", 5, "medium", false),
        one("codex-auto-review", "Codex Auto Review", 4, "medium", true),
    ])
}

impl Pretend {
    pub fn codex(&mut self) {
        loop {
            let message = self.hear();
            let id = &message["id"];
            let ok = |result: Value| self.say(&json!({"id": id, "result": result}));
            match message["method"].as_str().unwrap_or_default() {
                "initialize" => {
                    if self.script["old"] == true && env::args().any(|arg| arg == "--log-dir") {
                        eprintln!("error: unexpected argument '--log-dir' found");
                        process::exit(2);
                    }
                    ok(json!({}));
                }
                "account/read" if self.script["signed_out"] == true => {
                    ok(json!({"account": null, "requiresOpenaiAuth": true}));
                }
                "account/read" => ok(json!({"account": {"type": "chatgpt"}, "requiresOpenaiAuth": true})),
                "model/list" if self.script["models"] == "none" => {
                    self.say(&json!({"id": id, "error": {"code": -32603, "message": "no"}}));
                }
                "model/list" => ok(json!({"data": self.script.get("models").cloned().unwrap_or_else(models)})),
                "thread/start" if self.script["old"] == true => {
                    self.say(&json!({"id": id, "error": {"code": -32600, "message": "unknown field"}}));
                }
                "thread/start" => {
                    let mut made = json!({
                        "thread": {"id": "t1", "ephemeral": true, "environments": message["params"]["environments"]},
                        "sandbox": {"type": "readOnly", "networkAccess": false}, "approvalPolicy": "never",
                        "isolatedDynamicTools": message["params"]["isolatedDynamicTools"], "instructionSources": [],
                    });
                    for (name, value) in self.script["thread"].as_object().into_iter().flatten() {
                        made[name] = value.clone();
                    }
                    ok(made);
                }
                "mcpServerStatus/list" => ok(self.script.get("servers").cloned().unwrap_or(json!({"data": []}))),
                "turn/start" => {
                    let is_same = self.script["same"].as_u64() == Some(self.turns as u64);
                    let turn = format!("u{}", if is_same { self.turns - 1 } else { self.turns });
                    self.codex_turn(&turn, id);
                }
                _ => {}
            }
        }
    }

    fn tell(&self, method: &str, mut params: Value) {
        params["threadId"] = "t1".into();
        self.say(&json!({"method": method, "params": params}));
    }

    fn over(&self, turn: &str, status: &str, error: &Value) {
        self.tell("turn/completed", json!({"turn": {"id": turn, "status": status, "error": error}}));
    }

    /// Waits. Returns whether it was told to stop this turn meanwhile.
    fn codex_waits(&self, turn: &str, ms: u64) -> bool {
        let until = Instant::now() + Duration::from_millis(ms);
        loop {
            match self.input.recv_timeout(until.saturating_duration_since(Instant::now())) {
                Ok(message) => {
                    self.note(&message);
                    if message["method"] == "turn/interrupt" && message["params"]["turnId"] == turn {
                        return true;
                    }
                    self.say(&json!({"id": message["id"], "result": {}}));
                }
                Err(RecvTimeoutError::Timeout) => return false,
                Err(RecvTimeoutError::Disconnected) => process::exit(0),
            }
        }
    }

    fn codex_turn(&mut self, turn: &str, id: &Value) {
        let begun = json!({"turn": {"id": turn, "status": "inProgress"}});
        let answer = json!({"id": id, "result": begun});
        // The two come in any order.
        if self.turns.is_multiple_of(2) {
            self.say(&answer);
            self.tell("turn/started", begun);
        } else {
            self.tell("turn/started", begun);
            self.say(&answer);
        }
        let item = |kind: &str, id: &str, phase: &str| json!({"turnId": turn, "item": {"type": kind, "id": id, "phase": phase}});
        let piece = |id: &str, text: &str| json!({"turnId": turn, "itemId": id, "delta": text});
        let mut is_speaking = false;
        for step in self.turn() {
            if let Some(text) = step["say"].as_str() {
                if !std::mem::replace(&mut is_speaking, true) {
                    self.tell("item/started", item("agentMessage", "m1", "final_answer"));
                }
                self.tell("item/agentMessage/delta", piece("m1", text));
            } else if let Some(text) = step["mutter"].as_str() {
                self.tell("item/started", item("agentMessage", "c1", "commentary"));
                self.tell("item/agentMessage/delta", piece("c1", text));
            } else if let Some(text) = step["stray"].as_str() {
                // Something of another turn, and its end.
                self.tell("item/agentMessage/delta", json!({"turnId": "u-other", "itemId": "m9", "delta": text}));
                self.over("u-other", "completed", &Value::Null);
            } else if let Some(ms) = step["wait"].as_u64() {
                if self.codex_waits(turn, ms) {
                    if step["deaf"] == true {
                        thread::sleep(Duration::from_secs(60));
                    }
                    return self.over(turn, "interrupted", &Value::Null);
                }
            } else if let Some(error) = step.get("error") {
                self.tell("error", json!({"turnId": turn, "willRetry": true, "error": error}));
            } else if let Some(error) = step.get("fail") {
                return self.over(turn, "failed", error);
            } else if let Some(kind) = step["tool"].as_str() {
                self.tell("item/started", item(kind, "x1", ""));
            } else if let Some(method) = step["ask"].as_str() {
                self.say(&json!({"id": 900, "method": method, "params": {}}));
            } else if step.get("die").is_some() {
                process::exit(9);
            }
        }
        self.over(turn, "completed", &Value::Null);
    }
}
