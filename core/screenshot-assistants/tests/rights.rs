//! Whether the assistants could do what the user has allowed the app.
#![cfg(target_os = "macos")]

use std::ffi::c_void;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{self, Command, Stdio};
use std::sync::mpsc;
use std::time::Duration;
use std::{fs, thread};

use serde_json::{Value, json};

/// What tells the program that it has begun anew.
const MARK: &str = "SCREENSHOT_ASSISTANTS_ANEW";

/// Whose rights a process has.
fn responsible(process: u32) -> u32 {
    let name = c"responsibility_get_pid_responsible_for_pid";
    // SAFETY: The name ends with a zero, and nothing is loaded for it.
    let found = unsafe { libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr()) };
    assert!(!found.is_null());
    // SAFETY: This is what the function of that name looks like.
    let look = unsafe { std::mem::transmute::<*mut c_void, unsafe extern "C" fn(i32) -> i32>(found) };
    // SAFETY: Takes a number and returns one.
    let answer = unsafe { look(process.cast_signed()) };
    answer.cast_unsigned()
}

/// macOS asks the user before a program that has only its own rights may touch an external disk, even for its own file. So
/// it begins on the disk of the system, wherever it was built.
struct Copy(PathBuf);

impl Copy {
    fn of(program: &str) -> Self {
        let folder = PathBuf::from(format!("/tmp/screenshot-rights-{}", process::id()));
        fs::create_dir_all(&folder).unwrap();
        fs::copy(program, folder.join("program")).unwrap();
        Self(folder)
    }
}

impl Drop for Copy {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn it_begins_anew_with_no_rights_but_its_own() {
    let copy = Copy::of(env!("CARGO_BIN_EXE_pretend"));
    let mut command = Command::new(copy.0.join("program"));
    let mut child = command.args(["rights", "a b", "ü"]).stdin(Stdio::piped()).stdout(Stdio::piped()).spawn().unwrap();
    let (mut input, output) = (child.stdin.take().unwrap(), child.stdout.take().unwrap());
    input.write_all(b"hello\n").unwrap();
    let (send, told) = mpsc::channel();
    thread::spawn(move || {
        let mut line = String::new();
        let _ = BufReader::new(output).read_line(&mut line);
        let _ = send.send(line);
    });
    let Ok(told) = told.recv_timeout(Duration::from_secs(30)) else {
        let _ = child.kill();
        panic!("it has not come back");
    };
    let told: Value = serde_json::from_str(&told).unwrap();
    assert_eq!((&told["fine"], &told["heard"]), (&json!(true), &json!("hello")));
    assert_eq!((&told["pid"], &told["args"]), (&json!(child.id()), &json!(["rights", "a b", "ü"])));
    assert!(told["env"].as_array().unwrap().iter().all(|name| name != MARK), "{told}");
    assert_eq!(responsible(child.id()), child.id(), "it would still have the rights of whoever has started it");
    drop(input);
    assert!(child.wait().unwrap().success());
}

/// What the program that belongs to the app says, in a home without any assistant.
fn say(args: &[&str]) -> Vec<Value> {
    let mut command = Command::new(env!("CARGO_BIN_EXE_screenshot-assistants"));
    // It takes this for the second time, although it still has all the rights of the tests.
    let output = command.args(args).env("HOME", "/var/empty").env(MARK, "1").stdin(Stdio::null()).output().unwrap();
    assert!(!output.status.success());
    String::from_utf8(output.stdout).unwrap().lines().map(|line| serde_json::from_str(line).unwrap()).collect()
}

#[test]
fn with_more_rights_than_that_it_starts_nobody() {
    let refused = |name: &str| json!({"assistant": name, "trouble": "rights", "models": []});
    assert_eq!(say(&["look", "agy", "qwen"]), [refused("agy"), refused("qwen")]);
    assert_eq!(say(&["translate", "agy"]), [json!({"trouble": {"kind": "rights", "code": "rights"}})]);
}
