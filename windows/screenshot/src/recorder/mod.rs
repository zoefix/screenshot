//! The program that records, and that makes other files of movies. It is there only as long as somebody needs it, and
//! all the memory that pictures and sounds take goes with it. Nothing in here belongs on the thread with the windows,
//! apart from `Client`, which never waits.

mod client;
mod export;
mod once;

use std::io::{self, ErrorKind};
use std::process::{Child, ChildStdin, ChildStdout, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};
use std::thread::sleep;
use std::time::{Duration, Instant};

use screenshot_recording::RECORDER;

pub use self::client::{Client, Purpose, Told};
pub use self::export::{Insight, convert, look_into};
pub use self::once::{devices, repair};
use crate::studio::program;

/// Whether it gets to do without the capture service.
static IS_PLAIN: AtomicBool = AtomicBool::new(false);

/// For checks of what systems do that have no capture service.
pub fn do_without_service() {
    IS_PLAIN.store(true, Ordering::Relaxed);
}

/// Whether the program is where it should be.
pub fn is_there() -> bool {
    std::env::current_exe().is_ok_and(|own| own.with_file_name(RECORDER).is_file())
}

fn start(arguments: &[String]) -> io::Result<(Child, ChildStdin, ChildStdout)> {
    let mut child = program(RECORDER)?
        .args(arguments)
        .args(IS_PLAIN.load(Ordering::Relaxed).then_some("--plain"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()?;
    let (input, output) = child.stdin.take().zip(child.stdout.take()).ok_or(ErrorKind::BrokenPipe)?;
    Ok((child, input, output))
}

/// Waits until it has ended by itself, and ends it if that takes too long.
fn see_off(child: &Mutex<Child>, patience: Duration) {
    let deadline = Instant::now() + patience;
    loop {
        {
            let mut child = child.lock().unwrap_or_else(PoisonError::into_inner);
            match child.try_wait() {
                Ok(None) if Instant::now() < deadline => {}
                Ok(None) => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return;
                }
                _ => return,
            }
        }
        sleep(Duration::from_millis(30));
    }
}
