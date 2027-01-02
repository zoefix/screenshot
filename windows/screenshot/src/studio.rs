//! The program with the windows: settings, the guide after the first start, and updates. It is there only as long as one of
//! them is open, and gives all its memory back when it ends.

use std::io::{self, BufReader, ErrorKind};
use std::os::windows::process::CommandExt;
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Sender};
use std::thread;

use screenshot_settings::{FromStudio, Pane, StudioWindow, ToStudio, read_message, write_message};
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

#[derive(Debug)]
pub struct Studio {
    /// Tells it from those before, which may take their time to end.
    number: u32,
    child: Child,
    sender: Sender<ToStudio>,
    /// How often it was asked for a window.
    wishes: u32,
}

/// A program of this app, wherever it was installed.
pub fn program(name: &str) -> io::Result<Command> {
    let here = std::env::current_exe()?;
    let folder = here.parent().ok_or(ErrorKind::NotFound)?;
    let mut command = Command::new(folder.join(name));
    command.current_dir(folder).creation_flags(CREATE_NO_WINDOW.0);
    Ok(command)
}

impl Studio {
    /// `tell` gets every message, on another thread, and None when the program has ended.
    pub fn start(number: u32, tell: impl Fn(Option<FromStudio>) + Send + 'static) -> io::Result<Self> {
        let mut child = program(r"Studio\Screenshot Studio.exe")?
            .arg("--child")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()?;
        let (input, output) = child.stdin.take().zip(child.stdout.take()).ok_or(ErrorKind::BrokenPipe)?;
        let (sender, messages) = mpsc::channel::<ToStudio>();
        // A program that hangs must not keep this one waiting, so somebody else writes.
        thread::spawn(move || {
            let mut input = input;
            let _ = messages.into_iter().try_for_each(|message| write_message(&mut input, &message));
        });
        thread::spawn(move || {
            let mut output = BufReader::new(output);
            loop {
                match read_message(&mut output) {
                    Ok(Some(message)) => tell(Some(message)),
                    // A message of another version. The next one may make sense again.
                    Err(error) if error.kind() == ErrorKind::InvalidData => {}
                    Ok(None) | Err(_) => break,
                }
            }
            tell(None);
        });
        Ok(Self { number, child, sender, wishes: 0 })
    }

    pub fn number(&self) -> u32 {
        self.number
    }

    /// Whether it has been asked for more windows than these.
    pub fn has_missed_some(&self, shown: u32) -> bool {
        shown < self.wishes
    }

    pub fn show(&mut self, window: StudioWindow, pane: Option<Pane>, capture: Option<String>, movie: Option<String>) {
        self.wishes += 1;
        self.say(ToStudio::Show { window, pane, capture, movie });
    }

    pub fn say(&self, message: ToStudio) {
        // It has ended if nobody takes this, and that is told in another way.
        let _ = self.sender.send(message);
    }

    pub fn process(&self) -> u32 {
        self.child.id()
    }
}

impl Drop for Studio {
    /// It ends by itself when nobody talks to it any more. This only makes sure that nothing is left of it.
    fn drop(&mut self) {
        self.say(ToStudio::Close);
        let _ = self.child.try_wait();
    }
}

/// Lets the updater look for a new version, or install it. `tell` gets everything it says, on another thread, and None at the
/// end.
pub fn update(
    order: UpdateOrder,
    tell: impl Fn(Option<screenshot_settings::UpdateState>) + Send + 'static,
) -> io::Result<()> {
    let word = match order {
        UpdateOrder::Check => "check",
        UpdateOrder::Install => "install",
    };
    let mut child = program("screenshot-updater.exe")?
        .arg(word)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let output = child.stdout.take().ok_or(ErrorKind::BrokenPipe)?;
    thread::spawn(move || {
        let mut output = BufReader::new(output);
        while let Ok(Some(state)) = read_message(&mut output) {
            tell(Some(state));
        }
        let _ = child.wait();
        tell(None);
    });
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpdateOrder {
    Check,
    Install,
}
