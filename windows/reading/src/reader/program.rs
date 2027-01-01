//! The program that reads, as a process of its own.

use std::io::{self, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::sync::mpsc::{self, Sender};
use std::{env, thread};

use super::message::{Heard, Request, hear, send};
use super::picture::Picture;

const NAME: &str = if cfg!(windows) { "screenshot-reader.exe" } else { "screenshot-reader" };

/// Gets everything that a program says, on another thread.
pub type Tell = Box<dyn Fn(Heard) + Send>;

/// Whoever can start a program that reads.
pub trait Launch: Send + Sync {
    fn launch(&self, tell: Tell) -> io::Result<Box<dyn Program>>;
}

/// One that was started. It ends with this.
pub trait Program: Send {
    /// Does not wait until the program has heard it.
    fn say(&self, request: Request, picture: Option<Arc<Picture>>);
}

/// The one next to this program, or one that is somewhere else.
#[derive(Debug, Default)]
pub struct Beside {
    pub path: Option<PathBuf>,
}

struct Process {
    child: Child,
    talk: Talk,
}

impl Launch for Beside {
    fn launch(&self, tell: Tell) -> io::Result<Box<dyn Program>> {
        let path = match &self.path {
            Some(path) => path.clone(),
            None => env::current_exe()?.with_file_name(NAME),
        };
        let (their_input, input) = io::pipe()?;
        let (output, their_output) = io::pipe()?;
        let mut command = Command::new(path);
        command.stdin(their_input).stdout(their_output).stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(windows::Win32::System::Threading::CREATE_NO_WINDOW.0);
        }
        let child = command.spawn()?;
        // It holds the other ends of the pipes, and as long as anybody does, nobody notices that the program has ended.
        drop(command);
        Ok(Box::new(Process { child, talk: Talk::new(input, output, tell) }))
    }
}

impl Program for Process {
    fn say(&self, request: Request, picture: Option<Arc<Picture>>) {
        self.talk.say(request, picture);
    }
}

impl Drop for Process {
    /// At once, whatever it is doing, because that gives all of its memory back.
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

type Line = (Request, Option<Arc<Picture>>);

/// Writes and reads on threads of their own: a program that hangs must not keep anybody waiting. Both end when the
/// program does.
pub struct Talk(Sender<Line>);

impl Talk {
    pub fn new(input: impl Write + Send + 'static, output: impl Read + Send + 'static, tell: Tell) -> Self {
        let (sender, requests) = mpsc::channel::<Line>();
        thread::spawn(move || {
            let mut input = input;
            for (request, picture) in requests {
                let pixels = picture.as_ref().map_or(&[][..], |picture| picture.pixels());
                if send(&mut input, &request, pixels).is_err() {
                    break;
                }
            }
        });
        thread::spawn(move || {
            let mut output = BufReader::new(output);
            loop {
                match hear(&mut output) {
                    Ok(heard) if heard != Heard::Ended => tell(heard),
                    // There is no use in talking to somebody who makes no sense.
                    _ => break tell(Heard::Ended),
                }
            }
        });
        Self(sender)
    }

    pub fn say(&self, request: Request, picture: Option<Arc<Picture>>) {
        // It has ended if nobody takes this, and that is told in another way.
        let _ = self.0.send((request, picture));
    }
}
