use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::{env, io};

use serde_json::json;

use crate::process::{Surroundings, caged, private, remove, with_room, writable, write};

/// Where AGY would keep every conversation, in plain text.
const DIARIES: [&str; 4] = ["brain", "conversations", "implicit", "annotations"];
const TITLES: [&str; 4] = [
    "conversation_summaries.db",
    "conversation_summaries.db-wal",
    "conversation_summaries.db-shm",
    "conversation_summaries.db-journal",
];

/// Whether the system makes sure as well that it changes nothing but what is in our folder.
const IS_CAGED: bool = true;

const NAME: &str = "screenshot";
/// Where things go that nobody wants to have.
const NOWHERE: &str = if cfg!(windows) { "NUL" } else { "/dev/null" };
const RULES: &str = "---
name: screenshot
description: Translates and does nothing else.
mainAgent: true
subagent: false
inheritMcp: false
inheritCustomizations: false
excludeDefaultComponents: true
tools: []
---
# Rules
You only translate. You have no tools: you cannot read or write files, run commands or use the web, and you do not \
pretend to have done so.
";

/// A data folder of our own for AGY. It keeps the user's history, instructions and permissions out of the conversation,
/// and the conversation out of the user's history. The sign-in is not in there: that is in the system's key store.
pub(super) struct Home {
    folder: PathBuf,
}

impl Home {
    pub fn make(folder: PathBuf) -> io::Result<Self> {
        let home = Self { folder };
        home.wipe();
        private(&home.data())?;
        for diary in DIARIES {
            private(&home.data().join(diary))?;
            writable(&home.data().join(diary), false)?;
        }
        let rules = json!({"permissions": {
            "allow": [],
            "ask": [],
            "deny": ["read_file(*)", "write_file(*)", "command(*)", "read_url(*)", "execute_url(*)", "mcp(*)"],
        }});
        write(&home.data().join("settings.json"), &rules.to_string())?;
        let own = home.folder.join("config/agents").join(NAME);
        private(&own)?;
        write(&own.join("agent.md"), RULES)?;
        Ok(home)
    }

    /// Once a conversation is open, AGY needs no new files. From here on it cannot make any, and the list of titles that
    /// it already has open is no longer a file that anybody can find.
    pub fn shut(&self) -> io::Result<()> {
        for title in TITLES {
            match std::fs::remove_file(self.data().join(title)) {
                // Windows does not let go of a file that is open, and then it goes with the folder.
                Err(error) if error.kind() != io::ErrorKind::NotFound && !cfg!(windows) => return Err(error),
                _ => {}
            }
        }
        writable(&self.data(), false)
    }

    /// What to start, and what to tell it. Whatever it keeps for itself has its place in our folder.
    pub fn command(&self, program: &Path) -> io::Result<(PathBuf, Vec<OsString>)> {
        let folder = self.folder.to_string_lossy();
        let mut args = vec!["acp", "--sandbox", "--include-default-customizations=false", "--disable-telemetry"];
        args.extend(["--agent", NAME, "--gemini-dir", &folder]);
        // Its log names the account that it is signed in with.
        args.extend(["--log-file", NOWHERE]);
        if !IS_CAGED {
            return Ok((program.into(), args.iter().map(OsString::from).collect()));
        }
        let theirs = env::home_dir().ok_or(io::ErrorKind::NotFound)?.join(".gemini/settings.json");
        caged(program, &args, &self.folder, &theirs)
    }

    pub fn surroundings(&self, all: Surroundings) -> Surroundings {
        let mut all = with_room(all, &self.folder);
        // Nothing to run, so one that nobody is signed in to cannot open a browser either.
        all.push(("PATH".into(), self.folder.join("nothing").into()));
        if cfg!(unix) {
            all.push(("BROWSER".into(), "/usr/bin/false".into()));
        }
        // Only this exact value works.
        all.push(("AGY_CLI_DISABLE_AUTO_UPDATE".into(), "true".into()));
        all
    }

    fn data(&self) -> PathBuf {
        self.folder.join("antigravity-cli")
    }

    fn wipe(&self) {
        let _ = writable(&self.data(), true);
        for diary in DIARIES {
            let _ = writable(&self.data().join(diary), true);
        }
        remove(&self.folder);
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        self.wipe();
    }
}
