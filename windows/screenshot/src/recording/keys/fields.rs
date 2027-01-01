//! Finds out whether the keyboard is in a password field. Only UI Automation knows that, and to ask all kinds of
//! programs takes memory and may take forever. So another process of this program does it, which is there only as long
//! as letters are shown. It gets to know where the keyboard is, and nothing of what anybody types.

use std::io::{self, BufRead, BufReader, ErrorKind, Write};
use std::process::{Child, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use windows::Win32::Foundation::HWND;
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::Win32::UI::Accessibility::{
    CUIAutomation8, HWINEVENTHOOK, IUIAutomation2, IUIAutomationElement, SetWinEventHook, UIA_CustomControlTypeId,
    UIA_DocumentControlTypeId, UIA_PaneControlTypeId, UIA_WindowControlTypeId,
};
use windows::Win32::UI::WindowsAndMessaging::{
    DispatchMessageW, EVENT_OBJECT_FOCUS, EVENT_SYSTEM_FOREGROUND, GetClassNameW, GetForegroundWindow, GetMessageW,
    MSG, WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS,
};
use windows::core::Result;

use super::discretion::Look;
use crate::scrolling::is_out_of_reach;
use crate::studio::program;

/// Starts this program for nothing but this.
const ARGUMENT: &str = "--fields";
/// As long as it takes at most until the keyboard is where a key or a click sends it.
const SETTLE: Duration = Duration::from_millis(150);
/// Browsers say what is in a page only some time after somebody has asked for the first time.
const FIRST: Duration = Duration::from_secs(1);
/// Nobody waits longer than this for a program, in milliseconds.
const PATIENCE: u32 = 1000;
/// The windows and fields of terminals. They show by themselves what is typed unless it is a password, and nobody can tell
/// from outside when it is one.
const TERMINALS: [&str; 3] = ["ConsoleWindowClass", "TermControl", "xterm-helper-textarea"];

/// What the other process says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// The keyboard is somewhere else now.
    Moved,
    /// What a look has found. It is ordinary only if it is certain that nobody has to hide what goes into it.
    Field { number: u32, is_ordinary: bool },
}

impl Answer {
    fn line(self) -> String {
        match self {
            Self::Moved => "moved".to_owned(),
            Self::Field { number, is_ordinary: true } => format!("{number} ordinary"),
            Self::Field { number, is_ordinary: false } => format!("{number} unknown"),
        }
    }

    fn read(line: &str) -> Option<Self> {
        if line == "moved" {
            return Some(Self::Moved);
        }
        let (number, field) = line.split_once(' ')?;
        Some(Self::Field { number: number.parse().ok()?, is_ordinary: field == "ordinary" })
    }
}

fn write_look(look: Look) -> String {
    format!("{} {}", look.number, if look.is_patient { "later" } else { "now" })
}

fn read_look(line: &str) -> Option<Look> {
    let (number, time) = line.split_once(' ')?;
    Some(Look { number: number.parse().ok()?, is_patient: time != "now" })
}

#[derive(Debug)]
pub struct Fields {
    child: Child,
    looks: Sender<Look>,
}

impl Fields {
    /// `tell` gets every answer on another thread.
    pub fn start(tell: impl Fn(Answer) + Send + 'static) -> io::Result<Self> {
        let own = std::env::current_exe()?;
        let name = own.file_name().and_then(|name| name.to_str()).ok_or(ErrorKind::NotFound)?;
        let mut child =
            program(name)?.arg(ARGUMENT).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
        let (mut input, output) = child.stdin.take().zip(child.stdout.take()).ok_or(ErrorKind::BrokenPipe)?;
        let (looks, wanted) = mpsc::channel::<Look>();
        thread::spawn(move || {
            let _ = wanted.into_iter().try_for_each(|look| writeln!(input, "{}", write_look(look)));
        });
        thread::spawn(move || {
            let lines = BufReader::new(output).lines().map_while(io::Result::ok);
            lines.filter_map(|line| Answer::read(&line)).for_each(tell);
        });
        Ok(Self { child, looks })
    }

    /// If nobody answers, nothing is shown.
    pub fn ask(&self, look: Look) {
        let _ = self.looks.send(look);
    }
}

impl Drop for Fields {
    fn drop(&mut self) {
        let _ = self.child.kill();
    }
}

/// All that the other process does. It ends when nobody wants to know anything any more.
pub fn serve() -> std::result::Result<(), String> {
    let (sender, looks) = mpsc::channel();
    thread::spawn(move || {
        let lines = io::stdin().lock().lines().map_while(io::Result::ok);
        let _ = lines.filter_map(|line| read_look(&line)).try_for_each(|look| sender.send(look));
        std::process::exit(0);
    });
    thread::spawn(move || {
        // Without UI Automation every field stays unknown.
        let _ = look_around(&looks);
    });
    // SAFETY: The system calls the function on this thread, while it takes its messages.
    unsafe {
        for event in [EVENT_SYSTEM_FOREGROUND, EVENT_OBJECT_FOCUS] {
            SetWinEventHook(event, event, None, Some(moved), 0, 0, WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS);
        }
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).0 > 0 {
            DispatchMessageW(&message);
        }
    }
    Ok(())
}

fn say(answer: Answer) {
    if writeln!(io::stdout().lock(), "{}", answer.line()).is_err() {
        std::process::exit(0);
    }
}

unsafe extern "system" fn moved(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
    say(Answer::Moved);
}

fn look_around(looks: &Receiver<Look>) -> Result<()> {
    windows::core::init_mta()?;
    // SAFETY: Stays on this thread.
    let automation: IUIAutomation2 = unsafe {
        let automation: IUIAutomation2 = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER)?;
        automation.SetConnectionTimeout(PATIENCE)?;
        automation.SetTransactionTimeout(PATIENCE)?;
        automation
    };
    let mut known = Vec::new();
    while let Ok(mut look) = looks.recv() {
        // The last one is good for all before it as well.
        while let Ok(next) = looks.recv_timeout(if look.is_patient { SETTLE } else { Duration::ZERO }) {
            look = next;
        }
        let mut found = examine(&automation);
        if let Some((process, _)) = found
            && !known.contains(&process)
        {
            known.push(process);
            thread::sleep(FIRST);
            found = examine(&automation).filter(|(now, _)| *now == process);
        }
        let is_ordinary = found.is_some_and(|(_, is_ordinary)| is_ordinary);
        say(Answer::Field { number: look.number, is_ordinary });
    }
    Ok(())
}

/// The process that has the keyboard, and whether it is certain that nobody has to hide what is typed there.
fn examine(automation: &IUIAutomation2) -> Option<(i32, bool)> {
    // SAFETY: Only asks, and every answer may be an error.
    unsafe {
        // Programs of an administrator do not tell others anything that could be relied on.
        if is_out_of_reach(GetForegroundWindow().0.expose_provenance()) {
            return None;
        }
        let element = automation.GetFocusedElement().ok()?;
        let is_password = element.CurrentIsPassword().ok()?.as_bool();
        Some((element.CurrentProcessId().ok()?, !is_password && !is_terminal(&element) && says_enough(&element)))
    }
}

fn is_terminal(element: &IUIAutomationElement) -> bool {
    let mut name = [0; 64];
    // SAFETY: Only asks. The length goes along with the place for the name.
    let (length, class) = unsafe { (GetClassNameW(GetForegroundWindow(), &mut name), element.CurrentClassName()) };
    let window = String::from_utf16_lossy(&name[..length.max(0) as usize]);
    let class = class.map(|class| String::from_utf16_lossy(&class)).unwrap_or_default();
    TERMINALS.iter().any(|terminal| window == *terminal || class.contains(terminal))
}

/// Programs that draw everything themselves and tell nobody about it have nothing but a window, and browsers that are
/// not ready yet nothing but a page. Either may have a password field that nobody knows of.
fn says_enough(element: &IUIAutomationElement) -> bool {
    // SAFETY: As above.
    let (kind, framework) = unsafe { (element.CurrentControlType(), element.CurrentFrameworkId()) };
    let Ok(kind) = kind else { return false };
    let is_browser =
        || framework.is_ok_and(|name| matches!(String::from_utf16_lossy(&name).as_str(), "Chrome" | "Gecko"));
    let says_nothing = [UIA_WindowControlTypeId, UIA_PaneControlTypeId, UIA_CustomControlTypeId].contains(&kind);
    !says_nothing && (kind != UIA_DocumentControlTypeId || !is_browser())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_processes_understand_each_other() {
        for answer in [
            Answer::Moved,
            Answer::Field { number: 7, is_ordinary: true },
            Answer::Field { number: u32::MAX, is_ordinary: false },
        ] {
            assert_eq!(Answer::read(&answer.line()), Some(answer));
        }
        for look in [Look { number: 1, is_patient: true }, Look { number: 2, is_patient: false }] {
            assert_eq!(read_look(&write_look(look)), Some(look));
        }
    }

    #[test]
    fn whatever_makes_no_sense_is_not_ordinary() {
        for line in ["", "ordinary", "x ordinary", "1", "-1 ordinary"] {
            assert_eq!(Answer::read(line), None, "{line}");
        }
        assert_eq!(Answer::read("1 ordinary?"), Some(Answer::Field { number: 1, is_ordinary: false }));
    }
}
