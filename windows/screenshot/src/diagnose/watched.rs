//! The program under test, and what it says.

use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::Mutex;
use std::sync::mpsc::{self, Receiver};
use std::thread::{self, sleep};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW, WM_CLOSE};
use windows::core::w;

use super::usage::{self, Memory};
use crate::app::CLASS;

#[derive(Debug)]
pub struct Watched {
    child: Mutex<Child>,
    lines: Receiver<String>,
}

impl Watched {
    pub fn start() -> Result<Self, String> {
        let program = std::env::current_exe().map_err(|error| error.to_string())?;
        let mut child = Command::new(program)
            .arg("--watched")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|error| format!("the program does not start: {error}"))?;
        let output = child.stdout.take().ok_or("no output")?;
        let (sender, lines) = mpsc::channel();
        thread::spawn(move || {
            BufReader::new(output).lines().map_while(Result::ok).all(|line| sender.send(line).is_ok())
        });
        Ok(Self { child: Mutex::new(child), lines })
    }

    /// What it has said since somebody last listened, for when it did not do what it should.
    pub fn last_words(&self) -> String {
        self.lines.try_iter().collect::<Vec<_>>().join("; ")
    }

    /// Waits until the program says a word, and returns the numbers after it.
    pub fn wait(&self, word: &str) -> Result<Vec<i64>, String> {
        let mut heard = Vec::new();
        loop {
            let line = self
                .lines
                .recv_timeout(Duration::from_secs(10))
                .map_err(|_| format!("the program never said \"{word}\", but {heard:?}"))?;
            if line.starts_with("failed") || line.starts_with("trouble") {
                return Err(format!("the program says: {line}"));
            }
            if let Some(rest) = line.strip_prefix(word) {
                return Ok(rest.split_whitespace().filter_map(|number| number.parse().ok()).collect());
            }
            heard.push(line);
        }
    }

    fn process(&self) -> Result<u32, String> {
        self.child.lock().map(|child| child.id()).map_err(|error| error.to_string())
    }

    pub fn memory(&self) -> Result<Memory, String> {
        usage::memory(self.process()?).ok_or_else(|| "the memory of the program is unknown".into())
    }

    pub fn work(&self) -> Result<Duration, String> {
        usage::work(self.process()?).ok_or_else(|| "nobody knows how much the program works".into())
    }

    /// Asks it to end, as Windows does before it shuts down.
    pub fn quit(&self) -> Result<(), String> {
        // SAFETY: Only posts a message to the window of the program.
        unsafe {
            let window = FindWindowW(CLASS, w!("Screenshot")).map_err(|error| format!("no window: {error}"))?;
            PostMessageW(Some(window), WM_CLOSE, WPARAM(0), LPARAM(0)).map_err(|error| error.to_string())?;
        }
        let start = Instant::now();
        let mut child = self.child.lock().map_err(|error| error.to_string())?;
        while start.elapsed() < Duration::from_secs(5) {
            match child.try_wait() {
                Ok(Some(status)) if status.success() => return Ok(()),
                Ok(Some(status)) => return Err(format!("the program has ended with {status}")),
                _ => sleep(Duration::from_millis(20)),
            }
        }
        Err("the program does not end".into())
    }
}

impl Drop for Watched {
    fn drop(&mut self) {
        if let Ok(child) = self.child.get_mut() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}
