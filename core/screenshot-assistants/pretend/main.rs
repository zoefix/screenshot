//! Stands in for the assistants in the tests. It is started through a link in a fresh folder, or as a copy there, reads what to
//! do from `script.json` next to it, and writes down everything that it was told.

mod agy;
mod codex;
mod dsh;
mod qwen;

use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::time::Duration;
use std::{env, fs, process, thread};

use serde_json::{Value, json};

struct Pretend {
    folder: PathBuf,
    script: Value,
    input: Receiver<Value>,
    turns: usize,
    /// How often it was started, this time included.
    starts: usize,
}

fn main() {
    if env::args().nth(1).as_deref() == Some("rights") {
        return rights();
    }
    let me = PathBuf::from(env::args().next().unwrap_or_default());
    let folder = me.parent().map(PathBuf::from).unwrap_or_default();
    let script = fs::read_to_string(folder.join("script.json")).ok();
    let script: Value = script.and_then(|text| serde_json::from_str(&text).ok()).unwrap_or_default();
    let (send, input) = channel();
    let mut pretend = Pretend { folder, script, input, turns: 0, starts: 0 };
    let args: Vec<_> = env::args().skip(1).collect();
    let names: Vec<_> = env::vars().map(|(name, _)| name).collect();
    let place = env::current_dir().unwrap_or_default();
    pretend.note(&json!({"started": args, "env": names, "cwd": place, "pid": process::id()}));
    println!("Welcome! This line is not JSON.");

    let told = fs::read_to_string(pretend.folder.join("told.jsonl")).unwrap_or_default();
    pretend.starts = told.matches("\"started\"").count();
    if let Some(text) = pretend.script["dies"].as_str() {
        eprintln!("{text}");
        process::exit(1);
    }
    thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if let Ok(message) = serde_json::from_str(&line)
                && send.send(message).is_err()
            {
                return;
            }
        }
    });
    match args.first().map(String::as_str) {
        Some("app-server") => pretend.codex(),
        Some("acp") => pretend.agy(),
        Some("--profile") => pretend.dsh(),
        Some("--acp") => pretend.qwen(),
        _ => process::exit(64),
    }
}

/// Stands in for the program that starts the assistants: gives up its rights, and tells what has become of it since.
fn rights() {
    let is_fine = screenshot_assistants::give_up().is_ok();
    let mut heard = String::new();
    let _ = std::io::stdin().read_line(&mut heard);
    let args: Vec<_> = env::args().skip(1).collect();
    let names: Vec<_> = env::vars().map(|(name, _)| name).collect();
    println!("{}", json!({"fine": is_fine, "pid": process::id(), "args": args, "env": names, "heard": heard.trim()}));
    let _ = std::io::copy(&mut std::io::stdin(), &mut std::io::sink());
}

/// Whether nothing can be changed in the user's own home, wherever `HOME` points.
#[cfg(windows)]
fn is_home_closed() -> bool {
    let file = PathBuf::from(env::var_os("APPDATA").unwrap_or_default()).join(format!("pretend-{}", process::id()));
    let is_closed = fs::write(&file, "x").is_err();
    let _ = fs::remove_file(file);
    is_closed
}

#[cfg(not(windows))]
fn is_home_closed() -> bool {
    let test = "eval \"test -w ~$(/usr/bin/id -un)\"";
    process::Command::new("/bin/sh").args(["-c", test]).status().is_ok_and(|status| !status.success())
}

impl Pretend {
    fn note(&self, what: &Value) {
        let file = fs::OpenOptions::new().create(true).append(true).open(self.folder.join("told.jsonl"));
        if let Ok(mut file) = file {
            let _ = file.write_all(format!("{what}\n").as_bytes());
        }
    }

    fn say(&self, what: &Value) {
        let mut output = std::io::stdout().lock();
        if output.write_all(format!("{what}\n").as_bytes()).and_then(|()| output.flush()).is_err() {
            process::exit(0);
        }
    }

    fn answer(&self, to: &Value, answer: Result<Value, Value>) {
        let (name, value) = match answer {
            Ok(result) => ("result", result),
            Err(error) => ("error", error),
        };
        self.say(&json!({"jsonrpc": "2.0", "id": to["id"], name: value}));
    }

    fn hear(&self) -> Value {
        match self.input.recv() {
            Ok(message) => {
                self.note(&message);
                message
            }
            Err(_) => {
                if self.script["stays"] == true {
                    thread::sleep(Duration::from_secs(60));
                }
                self.note(&json!("left"));
                process::exit(0)
            }
        }
    }

    /// What to do in this turn. The last entry repeats.
    fn turn(&mut self) -> Vec<Value> {
        let all = self.script["turns"].as_array().cloned().unwrap_or_default();
        let steps = all.get(self.turns).or(all.last()).and_then(Value::as_array).cloned().unwrap_or_default();
        self.turns += 1;
        steps
    }

    /// Waits a little. Returns whether it was told to stop meanwhile.
    fn pause(&self, ms: u64, is_stop: impl Fn(&Value) -> bool) -> bool {
        match self.input.recv_timeout(Duration::from_millis(ms)) {
            Ok(message) => {
                self.note(&message);
                is_stop(&message)
            }
            Err(RecvTimeoutError::Timeout) => false,
            Err(RecvTimeoutError::Disconnected) => process::exit(0),
        }
    }

    // What AGY, DSH and Qwen have in common.

    fn update(&self, what: &Value) {
        let params = json!({"sessionId": "s1", "update": what});
        self.say(&json!({"jsonrpc": "2.0", "method": "session/update", "params": params}));
    }

    fn piece(&self, kind: &str, text: &str) {
        self.update(&json!({"sessionUpdate": kind, "content": {"type": "text", "text": text}}));
    }

    /// Answers a question the way the script says.
    fn converse(&mut self) -> Result<Value, Value> {
        for step in self.turn() {
            if let Some(text) = step["say"].as_str() {
                self.piece("agent_message_chunk", text);
            } else if let Some(text) = step["think"].as_str() {
                self.piece("agent_thought_chunk", text);
            } else if let Some(ms) = step["wait"].as_u64() {
                if self.pause(ms, |message| message["method"] == "session/cancel") {
                    if step["deaf"] == true {
                        thread::sleep(Duration::from_secs(60));
                    }
                    return Ok(json!({"stopReason": "cancelled"}));
                }
            } else if let Some(error) = step.get("fail") {
                return Err(error.clone());
            } else if let Some(again) = step["again"].as_object() {
                let mut params = json!({"sessionId": "s1", "active": true, "maxRetries": 7});
                params.as_object_mut().into_iter().for_each(|params| params.extend(again.clone()));
                self.say(&json!({"jsonrpc": "2.0", "method": "qwen/notify/session/retry-status", "params": params}));
            } else if step.get("tool").is_some() {
                self.update(&json!({"sessionUpdate": "tool_call", "toolCallId": "x", "title": "run"}));
            } else if step.get("ask").is_some() {
                let params = json!({"sessionId": "s1"});
                let ask =
                    json!({"jsonrpc": "2.0", "id": 900, "method": "session/request_permission", "params": params});
                self.say(&ask);
            } else if step.get("die").is_some() {
                process::exit(9);
            }
        }
        Ok(json!({"stopReason": "end_turn"}))
    }
}
