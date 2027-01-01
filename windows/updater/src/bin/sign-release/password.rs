use std::fmt;
use std::process::{Command, Stdio};

use crate::Result;

/// As few letters as a password may have that protects a file wherever it goes.
const SHORTEST: usize = 8;
/// A window of macOS in which the letters do not show. Whoever closes it has said no.
const WINDOW: &str = r#"on run arguments
    tell current application to activate
    set answer to display dialog (item 1 of arguments) default answer "" with hidden answer with title "Screenshot" buttons {"取消", "好"} default button 2 cancel button 1
    return text returned of answer
end run"#;

/// Of the backup. It goes from the window to the program that encrypts, and never to a disk, a terminal or a log.
#[derive(PartialEq, Eq)]
pub struct Password(String);

impl fmt::Debug for Password {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Password")
    }
}

impl Password {
    /// A new one, which has to be typed twice. So nobody finds out years later that it was another one.
    pub fn choose() -> Result<Self> {
        let mut hint = String::new();
        loop {
            let first = ask(&format!(
                "{hint}請為 Screenshot 的金鑰備份檔設定密碼，至少 {SHORTEST} 個字。\n\n忘記這個密碼，備份就打不開，請存在安全的地方。"
            ))?;
            if first.0.chars().count() < SHORTEST {
                hint = format!("密碼太短了，至少要 {SHORTEST} 個字。\n\n");
                continue;
            }
            if ask("請再輸入一次同一個密碼。")? == first {
                return Ok(first);
            }
            hint = "兩次輸入的密碼不一樣，請重新設定。\n\n".to_owned();
        }
    }

    pub fn enter() -> Result<Self> {
        ask("請輸入 Screenshot 金鑰備份檔的密碼。")
    }

    pub fn bytes(&self) -> &[u8] {
        self.0.as_bytes()
    }
}

fn ask(question: &str) -> Result<Password> {
    let mut window = Command::new("/usr/bin/osascript");
    let answer = window.args(["-e", WINDOW, question]).stdin(Stdio::null()).stderr(Stdio::null()).output()?;
    if !answer.status.success() {
        return Err("nobody has entered a password".into());
    }
    let text = String::from_utf8(answer.stdout)?;
    Ok(Password(text.strip_suffix('\n').unwrap_or(&text).to_owned()))
}

#[cfg(test)]
impl From<&str> for Password {
    fn from(text: &str) -> Self {
        Self(text.to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_tells_a_secret_by_accident() {
        assert_eq!(format!("{:?}", Password::from("open sesame")), "Password");
    }
}
