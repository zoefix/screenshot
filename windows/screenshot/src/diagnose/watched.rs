//! The program under test, and what it says.

use std::cell::RefCell;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{self, Child, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::sync::{Arc, Mutex};
use std::thread::{self, sleep};
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowExW, GetWindowThreadProcessId, PostMessageW, SMTO_ABORTIFHUNG, SendMessageTimeoutW, WM_CLOSE,
    WM_SETTINGCHANGE,
};
use windows::core::HSTRING;

use super::stage;
use super::usage::{self, Memory};
use crate::app::CLASS;
use crate::commands::Command;
use crate::resident::instance;

#[derive(Debug)]
pub struct Watched {
    /// Where it keeps everything.
    folder: PathBuf,
    options: Vec<&'static str>,
    child: Mutex<Child>,
    lines: RefCell<Receiver<String>>,
    /// What it has said while somebody was waiting for something else.
    heard: RefCell<Vec<String>>,
    /// What has happened to it during a selection.
    incidents: Arc<Mutex<Vec<String>>>,
}

fn spawn(
    folder: &Path,
    options: &[&str],
    incidents: &Arc<Mutex<Vec<String>>>,
) -> Result<(Child, Receiver<String>), String> {
    let program = std::env::current_exe().map_err(|error| error.to_string())?;
    let mut child = process::Command::new(program)
        .arg("--watched")
        .arg(folder)
        .args(options)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|error| format!("the program does not start: {error}"))?;
    let output = child.stdout.take().ok_or("no output")?;
    let (sender, lines) = mpsc::channel();
    let noted = Arc::clone(incidents);
    thread::spawn(move || {
        BufReader::new(output).lines().map_while(Result::ok).all(|line| {
            if let (true, Ok(mut noted)) = (
                ["postponed", "lost", "unheard", "taken", "painted"].iter().any(|word| line.starts_with(word)),
                noted.lock(),
            ) {
                noted.push(line.clone());
            }
            sender.send(line).is_ok()
        })
    });
    Ok((child, lines))
}

impl Watched {
    /// Everything that the program keeps goes into `folder`.
    pub fn start(folder: &Path, options: Vec<&'static str>) -> Result<Self, String> {
        let incidents = Arc::new(Mutex::new(Vec::new()));
        let (child, lines) = spawn(folder, &options, &incidents)?;
        let (folder, lines) = (folder.to_owned(), RefCell::new(lines));
        Ok(Self { folder, options, child: Mutex::new(child), lines, heard: RefCell::default(), incidents })
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// The programs with this name that it has started and that are still there.
    pub fn helpers(&self, name: &str) -> Result<Vec<u32>, String> {
        Ok(usage::children(self.process()?, name))
    }

    /// Ends these programs at once, without asking them.
    pub fn end_helpers(&self, name: &str) -> Result<(), String> {
        let helpers = self.helpers(name)?;
        if helpers.is_empty() {
            return Err(format!("there is no {name}"));
        }
        helpers.into_iter().try_for_each(usage::end)
    }

    /// Ends it together with these programs, as when the power is gone.
    pub fn cut_off(&self, name: &str) -> Result<(), String> {
        self.end_helpers(name)?;
        let mut child = self.child.lock().map_err(|error| error.to_string())?;
        child.kill().and_then(|()| child.wait()).map(drop).map_err(|error| format!("the program goes on: {error}"))
    }

    /// Once more after that, with everything that it has kept.
    pub fn start_again(&self) -> Result<(), String> {
        self.forget();
        let (child, lines) = spawn(&self.folder, &self.options, &self.incidents)?;
        *self.child.lock().map_err(|error| error.to_string())? = child;
        *self.lines.borrow_mut() = lines;
        Ok(())
    }

    /// The rest of everything that it has said with this word, from the start.
    pub fn incidents(&self, word: &str) -> Vec<String> {
        let all = self.incidents.lock().map(|all| all.clone()).unwrap_or_default();
        all.iter().filter_map(|line| Some(line.strip_prefix(word)?.trim().to_owned())).collect()
    }

    /// Whether it has said something like this already, and nobody has waited for it.
    pub fn has_said(&self, beginning: &str) -> bool {
        let mut heard = self.heard.borrow_mut();
        heard.extend(self.lines.borrow().try_iter());
        heard.iter().any(|line| line.starts_with(beginning))
    }

    /// What it has said that nobody has waited for, for when it did not do what it should.
    pub fn last_words(&self) -> String {
        let lines = self.lines.borrow();
        self.heard.borrow().iter().cloned().chain(lines.try_iter()).collect::<Vec<_>>().join("; ")
    }

    /// Only what the program says from now on counts.
    pub fn forget(&self) {
        self.heard.borrow_mut().clear();
        self.lines.borrow().try_iter().for_each(drop);
    }

    /// Waits until the program says something that begins like this, and returns the numbers after it.
    pub fn wait(&self, beginning: &str) -> Result<Vec<i64>, String> {
        let rest = self.wait_for_words(beginning)?;
        Ok(rest.split_whitespace().filter_map(|number| number.parse().ok()).collect())
    }

    /// The same with everything that comes after it.
    pub fn wait_for_words(&self, beginning: &str) -> Result<String, String> {
        let mut heard = self.heard.borrow_mut();
        if let Some(index) = heard.iter().position(|line| line.starts_with(beginning)) {
            return Ok(heard.remove(index)[beginning.len()..].trim().to_owned());
        }
        loop {
            let line = self.lines.borrow().recv_timeout(Duration::from_secs(10)).map_err(|_| {
                let (front, focus) = (stage::class_in_front(), stage::class_with_keyboard());
                format!("the program never said \"{beginning}\", with a {front} in front, and \"{focus}\" got the keys")
            })?;
            if line.starts_with("failed") || line.starts_with("trouble") {
                return Err(format!("the program says: {line}"));
            }
            match line.strip_prefix(beginning) {
                Some(rest) => return Ok(rest.trim().to_owned()),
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

    /// Its hidden window.
    pub fn window(&self) -> Result<HWND, String> {
        self.window_called("Screenshot")
    }

    /// The first of its windows with this name. Somebody may have the app open as well, so that alone does not tell.
    pub fn window_called(&self, name: &str) -> Result<HWND, String> {
        let (wanted, mut last, title) = (self.process()?, None, HSTRING::from(name));
        // SAFETY: Only asks.
        unsafe {
            while let Ok(window) = FindWindowExW(None, last, CLASS, &title) {
                last = Some(window);
                let mut process = 0;
                GetWindowThreadProcessId(window, Some(&mut process));
                if process == wanted {
                    return Ok(window);
                }
            }
        }
        Err(format!("the program has no window with the name {name}"))
    }

    /// Asks for something, as another start of the program does.
    pub fn ask(&self, command: Command) -> Result<(), String> {
        let (message, number) = (instance::message(), WPARAM(command.number()));
        // SAFETY: Only posts a message without pointers to the window of the program.
        unsafe { PostMessageW(Some(self.window()?), message, number, LPARAM(0)).map_err(|error| error.to_string()) }
    }

    /// Tells it that some setting has changed, as Windows does all the time.
    pub fn unsettle(&self) -> Result<(), String> {
        // SAFETY: Only sends a message without data to the window of the program.
        unsafe {
            let window = self.window()?;
            let (first, second) = (WPARAM(0), LPARAM(0));
            let answer = SendMessageTimeoutW(window, WM_SETTINGCHANGE, first, second, SMTO_ABORTIFHUNG, 2000, None);
            if answer.0 == 0 { Err("the program does not answer".into()) } else { Ok(()) }
        }
    }

    /// Asks it to end, as Windows does before it shuts down.
    pub fn quit(&self) -> Result<(), String> {
        // SAFETY: Only posts a message to the window of the program.
        unsafe {
            let window = self.window()?;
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
