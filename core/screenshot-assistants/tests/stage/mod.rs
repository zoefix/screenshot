//! A folder with a stand-in for an assistant in it.
// Each of the tests uses a part of this.
#![allow(dead_code)]

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::SeqCst};

use screenshot_assistants::{Assistant, Effort, End, Pick, Question, Session, Setup, Stop, Trouble, begin};
use serde_json::{Value, json};

pub struct Stage {
    pub folder: PathBuf,
}

const NAME: &str = if cfg!(windows) { "assistant.exe" } else { "assistant" };

/// Next to this test when it runs on another computer than the one that has built it.
fn stand_in() -> PathBuf {
    let built = PathBuf::from(env!("CARGO_BIN_EXE_pretend"));
    if built.is_file() { built } else { std::env::current_exe().unwrap().with_file_name(built.file_name().unwrap()) }
}

/// On Windows even those that are shut in have to be allowed to write down what they hear. Real places have a prefix there that most
/// programs do not understand.
fn open_to_all(folder: PathBuf) -> PathBuf {
    if !cfg!(windows) {
        return folder;
    }
    let plain = PathBuf::from(folder.to_str().unwrap().trim_start_matches(r"\\?\"));
    let mut command = std::process::Command::new("icacls");
    assert!(command.arg(&plain).args(["/setintegritylevel", "(OI)(CI)L"]).output().unwrap().status.success());
    plain
}

impl Stage {
    pub fn new(script: &Value) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        // Where the stand-ins of those that are shut in can still write down what they hear.
        let place = std::env::temp_dir().canonicalize().unwrap();
        let folder = place.join(format!("stage-{}-{}", std::process::id(), NEXT.fetch_add(1, SeqCst)));
        fs::create_dir_all(&folder).unwrap();
        let folder = open_to_all(folder);
        #[cfg(unix)]
        std::os::unix::fs::symlink(stand_in(), folder.join(NAME)).unwrap();
        #[cfg(windows)]
        fs::copy(stand_in(), folder.join(NAME)).unwrap();
        fs::write(folder.join("script.json"), script.to_string()).unwrap();
        Self { folder }
    }

    pub fn setup(&self, assistant: Assistant) -> Setup {
        let (work, program) = (self.folder.join("work"), Some(self.folder.join(NAME)));
        Setup { assistant, pick: None, work, program }
    }

    /// With what the user has chosen: a model, and an effort or nothing.
    pub fn picked(&self, assistant: Assistant, model: &str, effort: &str) -> Setup {
        Setup { pick: Pick::new(model, Effort::named(effort)), ..self.setup(assistant) }
    }

    pub fn begin(&self, assistant: Assistant) -> Result<Box<dyn Session>, Trouble> {
        begin(&self.setup(assistant), &Stop::never())
    }

    /// Everything that the assistant has noted: its starts, and each message that it got.
    pub fn told(&self) -> Vec<Value> {
        let all = fs::read_to_string(self.folder.join("told.jsonl")).unwrap_or_default();
        all.lines().map(|line| serde_json::from_str(line).unwrap()).collect()
    }

    pub fn noted(&self, name: &str) -> Option<Value> {
        self.told().into_iter().find_map(|note| note.get(name).cloned())
    }

    pub fn starts(&self) -> Vec<Value> {
        self.told().into_iter().filter(|note| note.get("started").is_some()).collect()
    }

    pub fn asked(&self, method: &str) -> Vec<Value> {
        self.told().into_iter().filter(|note| note["method"] == method).map(|note| note["params"].clone()).collect()
    }

    pub fn running(&self) -> usize {
        #[cfg(unix)]
        let is_alive = |process: &Value| {
            let mut command = std::process::Command::new("/bin/ps");
            command.args(["-p", &process.to_string()]).output().unwrap().status.success()
        };
        #[cfg(windows)]
        let is_alive = |process: &Value| {
            let mut command = std::process::Command::new("tasklist");
            let list = command.args(["/nh", "/fi", &format!("PID eq {process}")]).output().unwrap();
            String::from_utf8_lossy(&list.stdout).contains(&process.to_string())
        };
        self.starts().iter().filter(|start| is_alive(&start["pid"])).count()
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        #[cfg(unix)]
        let _ = std::process::Command::new("/bin/chmod").args(["-R", "u+w"]).arg(&self.folder).status();
        let _ = fs::remove_dir_all(&self.folder);
    }
}

pub fn question(text: &str) -> Question {
    Question { text: json!({"target": "zh-Hant", "blocks": [{"id": 1, "text": text}]}).to_string(), picture: None }
}

/// One question from start to end.
pub fn ask(session: &mut Box<dyn Session>, text: &str) -> (String, Result<End, Trouble>) {
    let mut all = String::new();
    let end = session.ask(&question(text), &Stop::never(), &mut |words| all.push_str(words));
    (all, end)
}

/// One question that is stopped as soon as something was heard.
pub fn cut(session: &mut Box<dyn Session>, text: &str) -> (String, Result<End, Trouble>) {
    let flag = Arc::new(AtomicBool::new(false));
    let is_over = flag.clone();
    let mut all = String::new();
    let end = session.ask(&question(text), &Stop::when(move || is_over.load(SeqCst)), &mut |words| {
        all.push_str(words);
        flag.store(true, SeqCst);
    });
    (all, end)
}
