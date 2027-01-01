use std::ffi::OsStr;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;

use super::Surroundings;
use super::group::{self, Exit};

/// The longest line that an assistant may send. Anything longer is not a conversation any more.
const LINE: u64 = 16 << 20;
/// How much of its error output is remembered.
const NOISE: usize = 8 << 10;
/// How long it may take to leave after its input was closed.
const LEAVE: Duration = Duration::from_millis(1500);
/// How long its code and last words may take after its output has closed, on a busy computer.
const ENDING: Duration = Duration::from_secs(2);

/// The process of an assistant, spoken to in lines of JSON. Reading and writing have threads of their own, so one that
/// hangs never blocks anybody.
#[derive(Debug)]
pub(crate) struct Child {
    process: std::process::Child,
    write: Option<Sender<Vec<u8>>>,
    read: Receiver<Value>,
    noise: Arc<Mutex<Vec<u8>>>,
    /// Closes with its error output.
    hushed: Receiver<()>,
}

pub(crate) enum Got {
    Message(Value),
    Nothing,
    Ended,
}

impl Child {
    pub fn start<A: AsRef<OsStr>>(
        program: &Path,
        args: &[A],
        surroundings: Surroundings,
        room: &Path,
    ) -> io::Result<Self> {
        let args: Vec<_> = args.iter().map(AsRef::as_ref).collect();
        #[cfg(windows)]
        let (program, args) = super::keeper::kept(program, &args, false)?;
        let mut command = Command::new(program);
        command.args(args).env_clear().envs(surroundings).current_dir(room);
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut command, super::keeper::UNSEEN);
        command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        // It may only be a wrapper around the real program. In a group of their own both can be ended at once. On Windows the one
        // that keeps them does that.
        #[cfg(unix)]
        std::os::unix::process::CommandExt::process_group(&mut command, 0);
        let mut process = command.spawn()?;
        let missing = || io::Error::from(io::ErrorKind::BrokenPipe);
        let mut stdin = process.stdin.take().ok_or_else(missing)?;
        let stdout = process.stdout.take().ok_or_else(missing)?;
        let mut stderr = process.stderr.take().ok_or_else(missing)?;

        let (write, lines) = mpsc::channel::<Vec<u8>>();
        thread::spawn(move || {
            for line in lines {
                if stdin.write_all(&line).and_then(|()| stdin.flush()).is_err() {
                    break;
                }
            }
        });
        let (send, read) = mpsc::channel();
        thread::spawn(move || listen(BufReader::new(stdout), &send));
        let noise = Arc::new(Mutex::new(Vec::new()));
        let kept = noise.clone();
        let (speaks, hushed) = mpsc::channel();
        thread::spawn(move || {
            let _speaks: Sender<()> = speaks;
            let mut part = [0; 1024];
            while let Ok(length @ 1..) = stderr.read(&mut part) {
                let mut kept = kept.lock().unwrap_or_else(PoisonError::into_inner);
                kept.extend_from_slice(&part[..length]);
                let extra = kept.len().saturating_sub(NOISE);
                kept.drain(..extra);
            }
        });
        Ok(Self { process, write: Some(write), read, noise, hushed })
    }

    pub fn send(&self, message: &Value) {
        let mut line = message.to_string().into_bytes();
        line.push(b'\n');
        if let Some(write) = &self.write {
            // A failure shows up as `Ended` when the answer is read.
            let _ = write.send(line);
        }
    }

    pub fn next(&mut self, wait: Duration) -> Got {
        match self.read.recv_timeout(wait) {
            Ok(message) => Got::Message(message),
            Err(RecvTimeoutError::Timeout) => Got::Nothing,
            Err(RecvTimeoutError::Disconnected) => Got::Ended,
        }
    }

    pub fn is_alive(&mut self) -> bool {
        group::exit(&mut self.process).is_none()
    }

    /// Its exit code, once it has ended by itself.
    pub fn code(&mut self) -> Option<i32> {
        let until = Instant::now() + ENDING;
        loop {
            match group::exit(&mut self.process) {
                Some(Exit::Code(code)) => return Some(code),
                None if Instant::now() < until => thread::sleep(Duration::from_millis(10)),
                _ => return None,
            }
        }
    }

    /// The end of its error output. Only for finding out what went wrong: it may name the user.
    pub fn noise(&self) -> String {
        // The last of it may still be on its way.
        let _ = self.hushed.recv_timeout(ENDING);
        String::from_utf8_lossy(&self.noise.lock().unwrap_or_else(PoisonError::into_inner)).into_owned()
    }
}

impl Drop for Child {
    fn drop(&mut self) {
        self.write = None;
        let until = Instant::now() + LEAVE;
        while self.is_alive() && Instant::now() < until {
            thread::sleep(Duration::from_millis(10));
        }
        // Even one that has left by itself may have left others behind.
        group::end(&mut self.process);
    }
}

fn listen(mut from: impl BufRead, to: &Sender<Value>) {
    let mut line = Vec::new();
    loop {
        line.clear();
        match from.by_ref().take(LINE).read_until(b'\n', &mut line) {
            Ok(length) if length > 0 && (length as u64) < LINE => {}
            _ => return,
        }
        // Some print the odd line of plain text first.
        if let Ok(message) = serde_json::from_slice::<Value>(&line)
            && message.is_object()
            && to.send(message).is_err()
        {
            return;
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::process::basic;

    fn shell(script: &str) -> Child {
        Child::start(Path::new("/bin/sh"), &["-c", script], basic(), Path::new("/")).unwrap()
    }

    fn message(child: &mut Child) -> Value {
        match child.next(Duration::from_secs(5)) {
            Got::Message(message) => message,
            _ => panic!("nothing was said"),
        }
    }

    #[test]
    fn a_wrapper_takes_the_real_program_with_it() {
        let mut child = shell("trap '' HUP; sleep 300 & echo \"{\\\"pid\\\": $!}\"; wait");
        let process = message(&mut child)["pid"].to_string();
        assert!(group::is_there(&process));
        drop(child);
        assert!(group::goes(&process), "still there");
    }

    #[test]
    fn one_that_has_left_leaves_nobody_behind() {
        for end in ["exit 3", "kill -9 $$"] {
            let mut child = shell(&format!("sleep 300 >&- 2>&- & echo \"{{\\\"pid\\\": $!}}\"; {end}"));
            let process = message(&mut child)["pid"].to_string();
            assert_eq!(child.code(), (end == "exit 3").then_some(3));
            assert!(!child.is_alive());
            drop(child);
            assert!(group::goes(&process), "still there after {end}");
        }
    }

    #[test]
    fn a_dead_one_can_be_written_to() {
        let mut child = shell("exit 7");
        assert!(matches!(child.next(Duration::from_secs(5)), Got::Ended));
        for _ in 0..50 {
            child.send(&Value::from("x".repeat(10_000)));
        }
        assert_eq!(child.code(), Some(7));
        assert!(!child.is_alive());
    }

    #[test]
    fn one_that_leaves_slowly_still_says_why() {
        let mut child = shell("exec >&-; sleep 0.7; echo 'the reason' >&2; exit 97");
        assert!(matches!(child.next(Duration::from_secs(5)), Got::Ended));
        assert_eq!((child.code(), &*child.noise()), (Some(97), "the reason\n"));
    }

    #[test]
    fn one_that_never_reads_blocks_nobody() {
        let child = shell("sleep 300");
        let began = Instant::now();
        for _ in 0..50 {
            child.send(&Value::from("x".repeat(100_000)));
        }
        drop(child);
        assert!(began.elapsed() < Duration::from_secs(4), "{:?}", began.elapsed());
    }

    #[test]
    fn only_the_end_of_its_errors_is_kept() {
        let noise = "i=0; while [ $i -lt 3000 ]; do echo 'noise noise noise' >&2; i=$((i+1)); done; echo 'the end' >&2";
        let mut child = shell(noise);
        assert!(matches!(child.next(Duration::from_secs(5)), Got::Ended));
        assert!(child.noise().ends_with("the end\n") && child.noise().len() <= NOISE);
    }

    #[test]
    fn other_output_is_skipped_and_endless_lines_end_it() {
        let mut child = shell("echo hello; echo '[1]'; echo '{\"a\":1}'");
        assert_eq!(message(&mut child)["a"], 1);
        let (send, get) = mpsc::channel();
        listen(BufReader::new(io::repeat(b'x').take(LINE + 10).chain(&b"\n{}\n"[..])), &send);
        drop(send);
        assert!(get.recv().is_err());
    }
}
