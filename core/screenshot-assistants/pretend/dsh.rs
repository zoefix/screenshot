//! DSH: its models are in groups, and there are none before somebody is signed in.

use std::path::Path;
use std::{env, fs, process};

use serde_json::{Value, json};

use super::Pretend;

/// Whose it is, and what it is called.
const MODELS: [[&str; 3]; 4] = [
    ["deepseek-official", "deepseek-flash", "DeepSeek-V4.1-Flash"],
    ["deepseek-official", "deepseek-v4-pro", "DeepSeek-V4-Pro"],
    ["deepseek-account", "deepseek-flash", "DeepSeek-V4.1-Flash"],
    ["deepseek-account", "deepseek-v4-pro", "DeepSeek-V4-Pro"],
];
const EFFORTS: [&str; 4] = ["off", "low", "high", "max"];

impl Pretend {
    pub fn dsh(&mut self) {
        let home = env::var("DSH_HOME").unwrap_or_default();
        let sign_in = env::var("SCREENSHOT_SIGN_IN").unwrap_or_default();
        self.note(&json!({
            "instructions": env::var("SCREENSHOT_INSTRUCTIONS").unwrap_or_default(),
            "own_home": env::var("HOME").is_ok_and(|other| other == home),
            "closed": is_home_closed(),
            "sign_in": sign_in.ends_with("/.credentials.yaml") && !sign_in.starts_with(&home),
        }));
        // This it leaves behind in any case.
        let _ = fs::write(Path::new(&home).join(".anonymous-user-id"), "0");
        // The one that its profile names.
        let (mut model, mut effort) = (value("deepseek-account", "none"), "high".to_owned());
        loop {
            let message = self.hear();
            let answer = match message["method"].as_str().unwrap_or_default() {
                "initialize" => Ok(json!({"protocolVersion": 1})),
                "session/new" => Ok(json!({"sessionId": "s1", "configOptions": self.options(&model, &effort)})),
                "session/set_config_option" => {
                    let wanted = message["params"]["value"].as_str().unwrap_or_default().to_owned();
                    let is_model = message["params"]["configId"] == "model";
                    if is_model && self.listed().iter().any(|listed| listed["value"] == *wanted) {
                        model = wanted;
                        Ok(json!({"configOptions": self.options(&model, &effort)}))
                    } else if !is_model && EFFORTS.contains(&&*wanted) {
                        effort = wanted;
                        Ok(json!({"configOptions": self.options(&model, &effort)}))
                    } else {
                        Err(json!({"code": -32602, "message": "Invalid params: unknown option"}))
                    }
                }
                "session/prompt" => self.converse(),
                _ => continue,
            };
            self.answer(&message, answer);
        }
    }

    fn listed(&self) -> Vec<Value> {
        let is_empty = self.script["signed_out"] == true;
        let all = if is_empty { json!([]) } else { self.script.get("models").cloned().unwrap_or(json!(MODELS)) };
        let one = |model: &Value| {
            let value = value(model[0].as_str()?, model[1].as_str()?);
            Some(json!({"group": model[0], "value": value, "name": model[2]}))
        };
        all.as_array().into_iter().flatten().filter_map(one).collect()
    }

    /// The one in use is among them even if there is no such model.
    fn options(&self, model: &str, effort: &str) -> Value {
        let mut all = self.listed();
        if all.iter().all(|listed| listed["value"] != model) {
            all.push(json!({"group": "deepseek-account", "value": model, "name": "none"}));
        }
        let groups = ["deepseek-account", "deepseek-official"].map(|group| {
            let its: Vec<_> = all.iter().filter(|listed| listed["group"] == group).collect();
            json!({"group": group, "options": its})
        });
        let efforts = EFFORTS.map(|effort| json!({"value": effort, "name": effort}));
        json!([
            {"id": "model", "type": "select", "currentValue": model, "options": groups},
            {"id": "reasoning_effort", "type": "select", "currentValue": effort, "options": efforts},
        ])
    }
}

/// Whether nothing can be changed in the user's own home, wherever `HOME` points.
fn is_home_closed() -> bool {
    let test = "eval \"test -w ~$(/usr/bin/id -un)\"";
    process::Command::new("/bin/sh").args(["-c", test]).status().is_ok_and(|status| !status.success())
}

fn value(whose: &str, model: &str) -> String {
    json!([whose, model]).to_string()
}
