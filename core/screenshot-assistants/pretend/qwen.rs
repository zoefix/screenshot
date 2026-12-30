//! Qwen Code, with the habits of the real one that nobody may notice here: unless its settings say otherwise it has
//! tools and memories, and programs listen to it. The user has made it write programs, work in a team and stay in a
//! cage.

use std::path::PathBuf;
use std::{env, fs, process};

use serde_json::{Value, json};

use super::Pretend;

const PLAN: &str = "https://token-plan.maas.qianwenaiapi.com/compatible-mode/v1";
/// What it lists for a model that it knows nothing about.
const ANY: &str = "none default low medium high xhigh max";

struct Qwen {
    home: PathBuf,
    settings: Value,
    /// Each with `id`, and if need be `value`, `name`, `url`, `efforts`, `now`, `shut` and `stubborn`. Without an
    /// address it belongs to the plan.
    models: Vec<Value>,
    model: String,
    effort: String,
}

impl Qwen {
    /// The second is the one that the user has chosen for their own work.
    fn new(script: &Value) -> Self {
        let one = |id: &str, efforts: &str, now: &str| json!({"id": id, "name": format!("[Token Plan] {id}"), "url": PLAN, "efforts": efforts, "now": now});
        let usual = [
            one("qwen3.8-max", "none low medium xhigh", "xhigh"),
            one("qwen4-max", "none low high xhigh", "high"),
            one("qwen3.8-flash", "none low medium xhigh", "xhigh"),
            one("glm-5.3", ANY, "default"),
            one("qwen-plain", "", ""),
        ];
        let models = script["models"].as_array().cloned().unwrap_or(usual.into());
        let home = PathBuf::from(env::var_os("QWEN_HOME").unwrap_or_default());
        let settings = fs::read_to_string(home.join("settings.json")).unwrap_or_default();
        let settings = serde_json::from_str(&settings).unwrap_or_default();
        let mut qwen = Self { home, settings, models, model: String::new(), effort: String::new() };
        if let Some(model) = qwen.models.get(1).or(qwen.models.first()).cloned() {
            qwen.take(&model);
        }
        qwen
    }

    fn value(model: &Value) -> String {
        let usual = || format!("{}(openai)", model["id"].as_str().unwrap_or_default());
        model["value"].as_str().map_or_else(usual, Into::into)
    }

    fn take(&mut self, model: &Value) {
        (self.model, self.effort) = (Self::value(model), model["now"].as_str().unwrap_or_default().into());
    }

    fn using(&self) -> &Value {
        self.models.iter().find(|model| Self::value(model) == self.model).unwrap_or(&Value::Null)
    }

    fn efforts(&self) -> Vec<String> {
        self.using()["efforts"].as_str().unwrap_or_default().split_whitespace().map(Into::into).collect()
    }

    /// What there is to choose from.
    fn menu(&self) -> Value {
        let one = |model: &Value| json!({"value": Self::value(model), "name": model["name"], "description": ""});
        let models: Vec<_> = self.models.iter().map(one).collect();
        let mut all = vec![
            json!({"id": "mode", "currentValue": "default", "options": []}),
            json!({"id": "model", "currentValue": self.model, "options": models}),
        ];
        let efforts: Vec<_> = self.efforts().iter().map(|effort| json!({"value": effort, "name": effort})).collect();
        if !efforts.is_empty() {
            all.push(json!({"id": "reasoning_effort", "currentValue": self.effort, "options": efforts}));
        }
        json!(all)
    }

    fn begun(&self) -> Value {
        let about = |model: &Value| {
            let url = model["url"].as_str().unwrap_or(PLAN);
            let meta = json!({"baseModelId": model["id"], "baseUrl": url, "authType": "openai"});
            json!({"modelId": Self::value(model), "name": model["name"], "_meta": meta})
        };
        let all: Vec<_> = self.models.iter().map(about).collect();
        let models = json!({"currentModelId": self.model, "availableModels": all});
        json!({"sessionId": "s1", "models": models, "configOptions": self.menu()})
    }

    /// What there is to choose from afterwards, or why it does not do that.
    fn set(&mut self, what: &Value, to: &Value) -> Result<Value, Value> {
        if what == "model" {
            let wanted = self.models.iter().find(|model| Self::value(model) == *to && model["shut"] != true).cloned();
            self.take(&wanted.ok_or_else(|| wrong("Missing credentials for this model"))?);
        } else {
            let refused = |why: &str| Err(json!({"code": -32602, "message": format!("Invalid params: {why}")}));
            let (all, to) = (self.efforts(), to.as_str().unwrap_or_default());
            let has = |word: &str| all.iter().any(|effort| effort == word);
            if !has(to) {
                return refused("Unknown reasoning effort");
            }
            // One that it knows nothing about has to think as it likes first, which is not at all if the user wants it
            // that way.
            let is_off = has("default") && self.effort == "none" && !["none", "default"].contains(&to);
            if self.using()["stubborn"] == true || is_off {
                return refused("Reasoning effort cannot be applied while thinking is disabled");
            }
            let own = self.using()["now"].as_str().unwrap_or_default().to_owned();
            self.effort = if to == "default" { own } else { to.into() };
        }
        Ok(json!({"configOptions": self.menu()}))
    }

    /// Read when a conversation begins, and again whenever it counts what is in there.
    fn prompt(&self) -> Option<String> {
        fs::read_to_string(self.switch("QWEN_SYSTEM_MD")?).ok()
    }

    /// It reads its own file of switches again and believes it more than the surroundings that it was started with.
    fn switch(&self, name: &str) -> Option<String> {
        let all = fs::read_to_string(self.home.join(".env")).unwrap_or_default();
        let value = all.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix('='))?;
        let quote = value.chars().next().filter(|letter| "'`".contains(*letter))?;
        value.strip_prefix(quote)?.strip_suffix(quote).map(Into::into)
    }

    fn holds(&self, script: &Value) -> Value {
        let has_tools = self.settings["tools"]["eager"] != json!([]) || self.settings["tools"]["mode"] != "direct";
        let tools = if has_tools { json!([{"name": "read_file", "tokens": 594}]) } else { json!([]) };
        let is_forgetful = self.settings["memory"]["enableManagedAutoMemory"] == false;
        let memories = if is_forgetful { json!([]) } else { json!([{"path": "auto memory", "tokens": 737}]) };
        json!({"v": 1, "usage": {
            "contextWindowSize": if self.prompt().is_none() { 0 } else { 1_000_000 },
            "builtinTools": script.get("tools").cloned().unwrap_or(tools), "mcpTools": [], "memoryFiles": memories,
            "instructionFiles": [{"path": "../qwen/output-language.md", "tokens": 12}],
            "skills": [{"name": "review", "tokens": 0, "loaded": false}]}})
    }

    /// All tools, also those that no model is told about.
    fn tools(&self, script: &Value) -> Value {
        let is_alone = self.switch("QWEN_CODE_ENABLE_AGENT_TEAM").as_deref() == Some("0");
        let team = if is_alone { json!([]) } else { json!([{"name": "team_create", "enabled": true}]) };
        json!({"v": 1, "initialized": true, "tools": script.get("aside").cloned().unwrap_or(team)})
    }
}

impl Pretend {
    pub fn qwen(&mut self) {
        let mut qwen = Qwen::new(&self.script);
        self.note(&json!({"theirs": env::var("QWEN_CODE_SYSTEM_DEFAULTS_PATH").unwrap_or_default()}));
        if qwen.switch("QWEN_SANDBOX").as_deref() != Some("false") {
            eprintln!("Sandbox command 'sandbox-exec' is installed but cannot run");
            process::exit(1);
        }
        loop {
            let message = self.hear();
            let params = &message["params"];
            let answer = match message["method"].as_str().unwrap_or_default() {
                "initialize" => {
                    let version = self.script["version"].as_str().unwrap_or("0.31.0");
                    let can = json!({"promptCapabilities": {"image": true}});
                    let about = json!({"name": "qwen-code", "version": version});
                    Ok(json!({"protocolVersion": 1, "agentInfo": about, "agentCapabilities": can}))
                }
                "session/new" => self.qwen_begins(&qwen),
                "session/set_config_option" => qwen.set(&params["configId"], &params["value"]),
                "qwen/status/session/context_usage" => Ok(qwen.holds(&self.script)),
                "qwen/status/workspace/tools" => Ok(qwen.tools(&self.script)),
                "qwen/status/session/hooks" => {
                    let is_quiet = qwen.settings["disableAllHooks"] == true && self.script["hooks"] != true;
                    Ok(json!({"v": 1, "disabled": is_quiet, "hooks": []}))
                }
                "session/prompt" => {
                    self.note(&json!({"model": qwen.model, "effort": qwen.effort}));
                    self.converse()
                }
                _ => continue,
            };
            self.answer(&message, answer);
        }
    }

    fn qwen_begins(&self, qwen: &Qwen) -> Result<Value, Value> {
        if self.script["signed_out"] == true {
            return Err(json!({"code": -32000, "message": "Authentication required"}));
        }
        let system = qwen.prompt().ok_or_else(|| wrong("missing system prompt file"))?;
        self.note(&json!({"instructions": system}));
        if self.script["subscription"] == true {
            let own = "$runtime|qwen-subscription|qwen3.8-max(qwen-subscription)";
            let models = json!({"currentModelId": own, "availableModels": []});
            let options = json!([{"id": "model", "currentValue": own, "options": []}]);
            return Ok(json!({"sessionId": "s1", "models": models, "configOptions": options}));
        }
        Ok(qwen.begun())
    }
}

/// It never says more in the message itself.
fn wrong(details: &str) -> Value {
    json!({"code": -32603, "message": "Internal error", "data": {"details": details}})
}
