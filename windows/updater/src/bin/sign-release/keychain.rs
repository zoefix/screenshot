use std::io::Write;
use std::process::{Command, Stdio};

use crate::Result;
use crate::keys::Keys;

const PROGRAM: &str = "/usr/bin/security";
/// What the entry is called.
const ACCOUNT: &str = "Screenshot";
pub const SERVICE: &str = "io.github.zoefix.screenshot.release-keys";

/// Refuses to replace anything.
pub fn keep(keys: &Keys) -> Result<()> {
    let mut keychain =
        Command::new(PROGRAM).arg("-i").stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::null()).spawn()?;
    let mut orders = keychain.stdin.take().ok_or("the keychain does not listen")?;
    // Without a program that may read it, macOS asks every time.
    writeln!(orders, "add-generic-password -a {ACCOUNT} -s {SERVICE} -T \"\" -w {}", keys.text())?;
    drop(orders);
    if keychain.wait()?.success() {
        Ok(())
    } else {
        Err(format!("the keychain did not take the keys, perhaps because it has some as {SERVICE} already").into())
    }
}

pub fn find() -> Result<Keys> {
    let wishes = ["find-generic-password", "-a", ACCOUNT, "-s", SERVICE, "-w"];
    let answer = Command::new(PROGRAM).args(wishes).stderr(Stdio::inherit()).output()?;
    if !answer.status.success() {
        return Err("the keychain did not give the keys away".into());
    }
    let text = String::from_utf8(answer.stdout).map_err(|_| "the entry in the keychain is no text")?;
    Keys::parse(text.trim()).ok_or_else(|| "the entry in the keychain has no keys".into())
}
