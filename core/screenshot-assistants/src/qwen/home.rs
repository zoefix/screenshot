use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::{env, fs, io};

use crate::process::{Surroundings, caged, private, remove, with_room, write};

/// No tools, and nothing besides the answer to a question: no memories, no titles, no reports, and above all no second
/// question to the model after every answer. An empty `eager` holds back all tools that there are or will be; those in
/// `deny` are exempt from that. In any other `mode` there would be one that runs what the model writes.
const SETTINGS: &str = include_str!("settings.json");
/// What Qwen writes there itself for "answer in the language that you are asked in". Its own words would be
/// instructions.
const LANGUAGE: &str = "<!-- qwen-code:llm-output-language: auto -->\n";
/// The same for what can only be switched in the surroundings.
const SWITCHES: [(&str, &str); 18] = [
    ("QWEN_WRITE_SYSTEM_MD", "false"),
    ("QWEN_TELEMETRY_ENABLED", "false"),
    ("QWEN_USAGE_STATISTICS_ENABLED", "false"),
    ("QWEN_DISABLE_AUTO_TITLE", "true"),
    ("QWEN_DEBUG_LOG_FILE", "false"),
    ("QWEN_CODE_SAFE_MODE", "false"),
    ("QWEN_CODE_SIMPLE", "false"),
    ("QWEN_CODE_ENABLE_OMNI", "0"),
    ("QWEN_CODE_ENABLE_AGENT_TEAM", "0"),
    ("QWEN_CODE_ENABLE_AGENT_COLLABORATION", "0"),
    ("QWEN_CODE_ENABLE_ARTIFACT", "0"),
    ("QWEN_CODE_ENABLE_LSP", "0"),
    ("QWEN_CODE_ENABLE_WORKFLOWS", "0"),
    ("QWEN_SANDBOX", "false"),
    ("QWEN_CODE_UNATTENDED_RETRY", "false"),
    ("DEBUG", "false"),
    ("DEBUG_MODE", "false"),
    ("ENABLE_WEB_SEARCH", "false"),
];

const ARGS: [&str; 2] = ["--acp", "--chat-recording=false"];

/// A home of our own for Qwen. It keeps the user's instructions, memories and servers out of the conversation, and the
/// conversation out of the user's history. How the user is signed in is known to Qwen from the user's own settings: it
/// is told where those are, and nobody else looks into them.
pub(super) struct Home {
    folder: PathBuf,
}

impl Home {
    pub fn make(folder: PathBuf, instructions: &str) -> io::Result<Self> {
        let home = Self { folder };
        remove(&home.folder);
        private(&home.folder)?;
        write(&home.folder.join("settings.json"), SETTINGS)?;
        write(&home.folder.join("output-language.md"), LANGUAGE)?;
        write(&home.prompt(), instructions)?;
        // The user's own files of this kind are read again with every conversation, and come before what a program was
        // started with. Only this one comes before those.
        let all = home.switches().into_iter().map(|(name, value)| line(name, &value)).collect::<Option<String>>();
        write(&home.folder.join(".env"), &all.ok_or(io::ErrorKind::InvalidFilename)?)?;
        Ok(home)
    }

    /// Qwen has read the instructions, and does not need them again.
    pub fn forget(&self) -> io::Result<()> {
        fs::remove_file(self.prompt())
    }

    /// What to start, and what to tell it. It would write settings of another version anew, and here these belong to the
    /// user.
    pub fn command(&self, program: &Path) -> io::Result<(PathBuf, Vec<OsString>)> {
        caged(program, &ARGS, &self.folder, &theirs())
    }

    pub fn surroundings(&self, all: Surroundings) -> Surroundings {
        let mut all = with_room(all, &self.folder);
        all.extend(self.switches().into_iter().map(|(name, value)| (name.into(), value.into())));
        all.push(("QWEN_HOME".into(), self.folder.clone().into()));
        all.push(("QWEN_RUNTIME_DIR".into(), self.folder.clone().into()));
        all.push(("QWEN_CODE_SYSTEM_DEFAULTS_PATH".into(), theirs().into()));
        // One process instead of two.
        all.push(("QWEN_CODE_NO_RELAUNCH".into(), "true".into()));
        all.push(("QWEN_CODE_MODELS_DEV_REFRESH".into(), "off".into()));
        if cfg!(unix) {
            all.push(("BROWSER".into(), "/usr/bin/false".into()));
        }
        all
    }

    fn switches(&self) -> Vec<(&'static str, String)> {
        // Everybody on Windows understands the other slash as well, and that one means nothing else in a file of settings.
        let prompt = self.prompt().to_string_lossy().into_owned();
        let system = ("QWEN_SYSTEM_MD", if cfg!(windows) { prompt.replace('\\', "/") } else { prompt });
        SWITCHES.iter().map(|(name, value)| (*name, (*value).to_owned())).chain([system]).collect()
    }

    fn prompt(&self) -> PathBuf {
        self.folder.join("prompt.md")
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        remove(&self.folder);
    }
}

/// The settings of the user. The lowest of all layers, so whatever ours say holds.
fn theirs() -> PathBuf {
    let own = env::var_os("QWEN_HOME").map(PathBuf::from).filter(|folder| folder.is_absolute());
    let folder = own.or_else(|| Some(env::home_dir()?.join(".qwen"))).unwrap_or_else(|| Path::new("/").into());
    folder.join("settings.json")
}

/// `None` for a value that cannot be written down there.
fn line(name: &str, value: &str) -> Option<String> {
    let quote = ['\'', '`'].into_iter().find(|quote| !value.contains([*quote, '\n', '\r', '\\']))?;
    Some(format!("{name}={quote}{value}{quote}\n"))
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    #[test]
    fn the_settings_leave_nothing_on() {
        let settings: Value = serde_json::from_str(SETTINGS).unwrap();
        for (place, wanted) in [
            ("/tools/eager", json!([])),
            ("/tools/mode", json!("direct")),
            ("/mcp/excluded", json!(["*"])),
            ("/general/chatRecording", json!(false)),
            ("/ui/enableFollowupSuggestions", json!(false)),
            ("/disableAllHooks", json!(true)),
            ("/privacy/usageStatisticsEnabled", json!(false)),
            ("/model/skipNextSpeakerCheck", json!(true)),
        ] {
            assert_eq!(settings.pointer(place), Some(&wanted), "{place}");
        }
    }

    #[test]
    fn a_value_in_quotes() {
        assert_eq!(line("A", "/x/Application Support/y").unwrap(), "A='/x/Application Support/y'\n");
        assert_eq!(line("A", "/Volumes/Hai's/y").unwrap(), "A=`/Volumes/Hai's/y`\n");
        assert!(["a\nB=1", "'`", "a\\"].iter().all(|value| line("A", value).is_none()));
    }
}
