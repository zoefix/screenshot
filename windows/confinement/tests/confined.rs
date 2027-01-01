//! In a process of its own, because there is no way back.

#![cfg(windows)]

use std::io::Write;
use std::os::windows::fs::OpenOptionsExt;
use std::process::Command;
use std::{env, fs, process};

use screenshot_confinement::confine;

const DELETE: u32 = 0x0001_0000;
const GENERIC_READ: u32 = 0x8000_0000;
const GENERIC_WRITE: u32 = 0x4000_0000;
const FILE_FLAG_DELETE_ON_CLOSE: u32 = 0x0400_0000;

fn starts_something() -> bool {
    Command::new("cmd.exe").args(["/c", "exit"]).status().is_ok()
}

#[test]
fn reads_but_changes_nothing_any_more() {
    let path = env::temp_dir().join(format!("screenshot-confinement-{}", process::id()));
    // Afterwards nobody here can delete it, so the system does.
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .access_mode(GENERIC_READ | GENERIC_WRITE | DELETE)
        .custom_flags(FILE_FLAG_DELETE_ON_CLOSE)
        .open(&path)
        .unwrap();
    file.write_all(b"before").unwrap();
    assert!(starts_something());

    confine().unwrap();

    assert_eq!(fs::read_to_string(&path).unwrap(), "before");
    assert!(fs::write(&path, "after").is_err());
    assert!(fs::write(path.with_extension("other"), "after").is_err());
    assert!(!starts_something());
    // What is open already still works, and that is how the answer gets out.
    file.write_all(b" and after").unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "before and after");
}
