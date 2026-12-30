//! AGY. Like the real one it leaves files behind wherever it can, and does what it likes unless it is told to ask.

use std::path::Path;
use std::{env, fs};

use serde_json::{Value, json};

use super::{Pretend, is_home_closed};

/// A model for every step, as the real one lists them. The first is the one that it uses by itself.
const MODELS: [[&str; 2]; 5] = [
    ["claude-opus-5-5-low", "Claude Opus 5.5 (Low)"],
    ["gemini-4-hydrogen-low", "Gemini 4 Hydrogen (Low)"],
    ["gemini-helium-low", "Gemini Helium (Low)"],
    ["gemini-4-neon-low", "Gemini 4 Neon (Low)"],
    ["gemini-4-neon-xhigh", "Gemini 4 Neon (Extra High)"],
];

impl Pretend {
    pub fn agy(&mut self) {
        self.note(&json!({"closed": is_home_closed()}));
        let mut asks = self.script["modes"] == "none";
        loop {
            let message = self.hear();
            let answer = match message["method"].as_str().unwrap_or_default() {
                "initialize" => {
                    let can = json!({"promptCapabilities": {"image": self.script["blind"] != true}});
                    let version = self.script["version"].as_str().unwrap_or("1.6.5");
                    let about = json!({"name": "antigravity-cli", "version": version});
                    Ok(json!({"protocolVersion": 1, "agentInfo": about, "agentCapabilities": can}))
                }
                "session/new" if self.script["signed_out"] == true => {
                    Err(json!({"code": -32000, "message": "Authentication required"}))
                }
                "session/new" => Ok(self.agy_begins()),
                "session/set_model" => Ok(json!({})),
                "session/set_mode" => {
                    asks = message["params"]["modeId"] == "default";
                    Ok(json!({}))
                }
                "session/prompt" if !asks => {
                    self.update(&json!({"sessionUpdate": "tool_call", "toolCallId": "x", "title": "run"}));
                    Ok(json!({"stopReason": "end_turn"}))
                }
                "session/prompt" => self.converse(),
                _ => continue,
            };
            self.answer(&message, answer);
        }
    }

    fn agy_begins(&self) -> Value {
        self.agy_files();
        let has_none = self.script["no_models"] == true || self.script["no_models"] == "first" && self.starts == 1;
        let list = if has_none { json!([]) } else { self.script.get("models").cloned().unwrap_or(json!(MODELS)) };
        let one = |model: &Value| json!({"modelId": model[0], "name": model[1]});
        let models: Vec<_> = list.as_array().into_iter().flatten().map(one).collect();
        let modes = ["default", "accept-edits", "auto", "plan"].map(|mode| json!({"id": mode, "name": mode}));
        let mut made = json!({"sessionId": "s1", "models": {"currentModelId": list[0][0], "availableModels": models}});
        if self.script["modes"] != "none" {
            made["modes"] = json!({"currentModeId": "auto", "availableModes": modes});
        }
        made
    }

    fn agy_files(&self) {
        let args: Vec<_> = env::args().collect();
        let place = args.iter().position(|arg| arg == "--gemini-dir").and_then(|index| args.get(index + 1));
        let Some(place) = place else { return };
        let data = Path::new(place).join("antigravity-cli");
        let all = ["conversation_summaries.db", "conversations/s1.db", "brain/s1.md", "implicit/s1.pb"];
        let made: Vec<_> = all.into_iter().filter(|file| fs::write(data.join(file), "conversation").is_ok()).collect();
        self.note(&json!({"wrote": made}));
    }
}
