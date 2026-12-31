//! The program under test, and what it says.

use std::cell::RefCell;
use std::io::{BufRead, BufReader};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::thread::{self, sleep};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, PostMessageW, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_CLOSE, WM_SETTINGCHANGE,
};
use windows::core::w;

use super::usage::{self, Memory};
use crate::app::CLASS;

#[derive(Debug)]
pub struct Watched {
    child: Mutex<Child>,
    lines: Receiver<String>,
    /// What it has said while somebody was waiting for something else.
    heard: RefCell<Vec<String>>,
    /// What has happened to it during a selection.
    incidents: Arc<Mutex<Vec<String>>>,
}

impl Watched {
    pub fn start(is_plain: bool) -> Result<Self, String> {
        let program = std::env::current_exe().map_err(|error| error.to_string())?;
        let mut child = Command::new(program)
            .arg("--watched")
            .args(is_plain.then_some("--plain"))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|error| format!("the program does not start: {error}"))?;
        let output = child.stdout.take().ok_or("no output")?;
        let (sender, lines) = mpsc::channel();
        let incidents = Arc::new(Mutex::new(Vec::new()));
        let noted = Arc::clone(&incidents);
        thread::spawn(move || {
            BufReader::new(output).lines().map_while(Result::ok).all(|line| {
                if let (true, Ok(mut noted)) =
                    (["postponed", "lost"].iter().any(|word| line.starts_with(word)), noted.lock())
                {
                    noted.push(line.clone());
                }
                sender.send(line).is_ok()
            })
        });
        Ok(Self { child: Mutex::new(child), lines, heard: RefCell::default(), incidents })
    }

    /// The rest of everything that it has said with this word, from the start.
    pub fn incidents(&self, word: &str) -> Vec<String> {
        let all = self.incidents.lock().map(|all| all.clone()).unwrap_or_default();
        all.iter().filter_map(|line| Some(line.strip_prefix(word)?.trim().to_owned())).collect()
    }

    /// What it has said that nobody has waited for, for when it did not do what it should.
    pub fn last_words(&self) -> String {
        self.heard.borrow().iter().cloned().chain(self.lines.try_iter()).collect::<Vec<_>>().join("; ")
    }

    /// Only what the program says from now on counts.
    pub fn forget(&self) {
        self.heard.borrow_mut().clear();
        self.lines.try_iter().for_each(drop);
    }

    /// Waits until the program says something that begins like this, and returns the numbers after it.
    pub fn wait(&self, beginning: &str) -> Result<Vec<i64>, String> {
        let numbers = |line: &str| -> Option<Vec<i64>> {
            Some(line.strip_prefix(beginning)?.split_whitespace().filter_map(|number| number.parse().ok()).collect())
        };
        let mut heard = self.heard.borrow_mut();
        if let Some(index) = heard.iter().position(|line| numbers(line).is_some()) {
            return Ok(numbers(&heard.remove(index)).unwrap_or_default());
        }
        loop {
            let line = self
                .lines
                .recv_timeout(Duration::from_secs(10))
                .map_err(|_| format!("the program never said \"{beginning}\""))?;
            if line.starts_with("failed") || line.starts_with("trouble") {
                return Err(format!("the program says: {line}"));
            }
            match numbers(&line) {
                Some(numbers) => return Ok(numbers),
                None => heard.push(line),
            }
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

    /// Tells it that some setting has changed, as Windows does all the time.
    pub fn unsettle(&self) -> Result<(), String> {
        // SAFETY: Only sends a message without data to the window of the program.
        unsafe {
            let window = FindWindowW(CLASS, w!("Screenshot")).map_err(|error| format!("no window: {error}"))?;
            let (first, second) = (WPARAM(0), LPARAM(0));
            let answer = SendMessageTimeoutW(window, WM_SETTINGCHANGE, first, second, SMTO_ABORTIFHUNG, 2000, None);
            if answer.0 == 0 { Err("the program does not answer".into()) } else { Ok(()) }
        }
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
