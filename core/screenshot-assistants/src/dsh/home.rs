use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::{env, io};

use crate::process::{Surroundings, caged, private, remove, with_path, with_room, write};

const NAME: &str = "screenshot";
const PROFILE: &str = r#"{"name": "dsh-profile-screenshot", "private": true, "dsh": {"profile": {"bundles": []}}}"#;
const PARTS: &str = include_str!("parts.yml");

/// A home of our own for DSH, which goes with the conversation. Nothing that is translated gets into it: the talk stays
/// in memory.
pub(super) struct Home {
    folder: PathBuf,
    /// Where the user's own DSH keeps the sign-in. DSH reads it there; nobody copies it.
    sign_in: PathBuf,
}

impl Home {
    pub fn make(folder: PathBuf) -> io::Result<Self> {
        remove(&folder);
        let theirs = env::var_os("DSH_HOME").map(PathBuf::from).filter(|folder| folder.is_absolute());
        let theirs = theirs.or_else(|| Some(env::home_dir()?.join(".dsh"))).ok_or(io::ErrorKind::NotFound)?;
        let home = Self { folder, sign_in: theirs.join(".credentials.yaml") };
        let profile = home.folder.join("profiles").join(NAME);
        private(&profile)?;
        write(&profile.join("package.json"), PROFILE)?;
        write(&profile.join("cordis.patch.yml"), PARTS)?;
        Ok(home)
    }

    /// What to start, and what to tell it.
    pub fn command(&self, program: &Path) -> io::Result<(PathBuf, Vec<OsString>)> {
        caged(program, &["--profile", NAME], &self.folder, &self.sign_in)
    }

    pub fn surroundings(&self, program: &Path, instructions: &str) -> Surroundings {
        let mut all = with_room(with_path(program), &self.folder);
        let mut set = |name: &str, value: PathBuf| all.push((name.into(), value.into()));
        // Whatever it looks for in the user's home, now or some day, it finds nothing.
        set("HOME", self.folder.clone());
        if cfg!(windows) {
            set("USERPROFILE", self.folder.clone());
        }
        set("DSH_HOME", self.folder.clone());
        set("DSH_TELEMETRY_DISABLED", "1".into());
        set("SCREENSHOT_SIGN_IN", self.sign_in.clone());
        set("SCREENSHOT_INSTRUCTIONS", literal(instructions).into());
        all
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        remove(&self.folder);
    }
}

/// DSH takes `{{…}}` for the name of something that it has to fill in. In the instructions they are just braces, so
/// something that nobody can see stands between them.
fn literal(text: &str) -> String {
    let mut all = String::with_capacity(text.len());
    for letter in text.chars().filter(|letter| *letter != '\0') {
        if letter == '{' && all.ends_with('{') {
            all.push('\u{200b}');
        }
        all.push(letter);
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn braces_are_just_braces() {
        for (text, wanted) in [
            ("{{user}} is", "{\u{200b}{user}} is"),
            ("{{{{", "{\u{200b}{\u{200b}{\u{200b}{"),
            ("{a} {b}}", "{a} {b}}"),
            ("a\0b", "ab"),
        ] {
            let all = literal(text);
            assert!(all == wanted && !all.contains("{{"), "{all:?}");
        }
    }

    /// A part that could do something would have to be written down here as well.
    #[test]
    fn nothing_but_these_parts() {
        let name = |line: &'static str| line.split_once("name: '@deepseek-ai/dsh-")?.1.split('\'').next();
        let parts: Vec<_> = PARTS.lines().filter_map(name).collect();
        let wanted = "llm llm-retry session-store session-data-persisted session-projection agent agent-loop tools \
            tool-registry-native system-prompt credentials-local authorization deepseek-account deepseek-auth \
            llm-deepseek-account llm-deepseek-api-key session-persistence-jsonl acp-app acp";
        assert_eq!(parts, wanted.split_whitespace().collect::<Vec<_>>());
        assert_eq!(PARTS.matches("name:").count(), parts.len(), "none from anywhere else");
        assert!(PROFILE.contains(r#""bundles": []"#));
    }
}
