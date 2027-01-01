//! What `screenshot-reader.exe` does: it reads one picture after the other for as long as somebody asks.

use std::fmt;
use std::io::{self, BufRead, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, SyncSender};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::thread;
use std::time::{Duration, Instant};

use screenshot_settings::read_message;

use super::message::{Answer, Request, Urgency, receive_pixels, send, send_result};
use super::picture::Picture;
use crate::reading::{Problem, Reading};

/// How often those who wait hear that somebody is still at work.
const SIGN: Duration = Duration::from_millis(500);

/// Whoever finds the text.
pub trait Engine {
    fn read(&mut self, picture: Picture, urgency: Urgency, waiting: &Waiting<'_>) -> Result<Reading, Problem>;
}

/// Somebody who waits for a picture to be read.
pub struct Waiting<'a> {
    is_over: &'a AtomicBool,
    tell: &'a (dyn Fn() + Sync),
    told: Mutex<Instant>,
}

impl fmt::Debug for Waiting<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Waiting").field("is_over", self.is_over).finish_non_exhaustive()
    }
}

impl<'a> Waiting<'a> {
    fn new(is_over: &'a AtomicBool, tell: &'a (dyn Fn() + Sync)) -> Self {
        Self { is_over, tell, told: Mutex::new(Instant::now()) }
    }

    /// Fails when nobody waits any more. Has to be called again and again, from any thread, because it is also the sign
    /// that the work goes on.
    pub fn check(&self) -> Result<(), Problem> {
        if self.is_over.load(Ordering::Relaxed) {
            return Err(Problem::Stopped);
        }
        let mut told = self.told.lock().unwrap_or_else(PoisonError::into_inner);
        if told.elapsed() >= SIGN {
            *told = Instant::now();
            drop(told);
            (self.tell)();
        }
        Ok(())
    }
}

impl Waiting<'static> {
    /// Somebody who waits for as long as it takes, for tests.
    pub fn patiently() -> Self {
        static NEVER: AtomicBool = AtomicBool::new(false);
        static NOBODY: fn() = || {};
        Self::new(&NEVER, &NOBODY)
    }
}

/// A picture that has come in.
struct Errand {
    id: u32,
    picture: Picture,
    urgency: Urgency,
    is_over: Arc<AtomicBool>,
}

/// Answers everything that comes in, until the input ends or nobody has asked for anything for as long as `rest`.
/// `open` makes the engine, at once and not when it is needed, and tries again for the next picture when that has
/// failed.
pub fn serve<E: Engine>(
    input: impl BufRead + Send + 'static,
    mut output: impl Write + Send,
    mut open: impl FnMut() -> Option<E>,
    rest: Duration,
) -> io::Result<()> {
    let (sender, errands) = mpsc::sync_channel(1);
    thread::spawn(move || listen(input, &sender));
    let mut engine = open();
    while let Ok(Errand { id, picture, urgency, is_over }) = errands.recv_timeout(rest) {
        engine = engine.or_else(&mut open);
        let result = {
            let output = Mutex::new(&mut output);
            let tell = || {
                let mut output = output.lock().unwrap_or_else(PoisonError::into_inner);
                // Whoever does not hear this does not hear the result either, and that is an error.
                let _ = send(&mut **output, &Answer::Busy { id }, &[]);
            };
            match &mut engine {
                Some(engine) => engine.read(picture, urgency, &Waiting::new(&is_over, &tell)).map(Reading::tidied),
                None => Err(Problem::Failed),
            }
        };
        send_result(&mut output, id, result)?;
    }
    Ok(())
}

/// Takes what comes in, also while a picture is being read. Without anybody who could ask, nobody waits any more.
fn listen(mut input: impl BufRead, errands: &SyncSender<Errand>) {
    let mut current: Vec<(u32, Weak<AtomicBool>)> = Vec::new();
    while let Ok(Some(request)) = read_message::<Request>(&mut input) {
        match request {
            Request::Read { id, width, height, scale, urgency } => {
                let pixels = receive_pixels(&mut input, width, height).ok();
                let picture = pixels.and_then(|pixels| Picture::new(width, height, scale, pixels));
                // What comes next is no request, whatever it looks like.
                let Some(picture) = picture else { break };
                let is_over = Arc::new(AtomicBool::new(false));
                current.retain(|(_, is_over)| is_over.strong_count() > 0);
                current.push((id, Arc::downgrade(&is_over)));
                if errands.send(Errand { id, picture, urgency, is_over }).is_err() {
                    break;
                }
            }
            Request::Stop { id } => end(current.iter().filter(|(other, _)| *other == id)),
        }
    }
    end(current.iter());
}

fn end<'a>(errands: impl Iterator<Item = &'a (u32, Weak<AtomicBool>)>) {
    for is_over in errands.filter_map(|(_, is_over)| is_over.upgrade()) {
        is_over.store(true, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use std::io::{BufReader, PipeReader, PipeWriter};
    use std::thread::{JoinHandle, sleep};

    use super::*;
    use crate::reader::message::{Heard, hear};

    /// Takes one pixel for a picture that is done at once, and every other one for a picture that is never done.
    struct Slow;

    impl Engine for Slow {
        fn read(&mut self, picture: Picture, _: Urgency, waiting: &Waiting<'_>) -> Result<Reading, Problem> {
            while picture.width() > 1 {
                waiting.check()?;
                sleep(Duration::from_millis(1));
            }
            Ok(Reading { width: 1, height: 1, scale: picture.scale(), ..Reading::default() })
        }
    }

    struct Service {
        input: PipeWriter,
        output: BufReader<PipeReader>,
        thread: JoinHandle<io::Result<()>>,
    }

    impl Service {
        fn new(open: impl FnMut() -> Option<Slow> + Send + 'static, rest: Duration) -> Self {
            let ((their_input, input), (output, their_output)) = (io::pipe().unwrap(), io::pipe().unwrap());
            let thread = thread::spawn(move || serve(BufReader::new(their_input), their_output, open, rest));
            Self { input, output: BufReader::new(output), thread }
        }

        fn ask(&mut self, id: u32, width: u32) {
            let request = Request::Read { id, width, height: 1, scale: 2.0, urgency: Urgency::Wish };
            send(&mut self.input, &request, &vec![0; width as usize * 4]).unwrap();
        }

        fn result(&mut self) -> (u32, Result<Reading, Problem>) {
            loop {
                if let Heard::Done(id, result) = hear(&mut self.output).unwrap() {
                    return (id, result);
                }
            }
        }
    }

    const LONG: Duration = Duration::from_secs(60);

    #[test]
    fn answers_one_after_the_other_and_ends_with_the_input() {
        let mut service = Service::new(|| Some(Slow), LONG);
        for id in 1..4 {
            service.ask(id, 1);
            let (answered, result) = service.result();
            assert_eq!((answered, result.unwrap().scale), (id, 2.0));
        }
        drop(service.input);
        service.thread.join().unwrap().unwrap();
    }

    #[test]
    fn stops_in_the_middle_and_goes_on_with_the_next_one() {
        let mut service = Service::new(|| Some(Slow), LONG);
        service.ask(1, 2);
        // Others do not mind.
        send(&mut service.input, &Request::Stop { id: 9 }, &[]).unwrap();
        assert_eq!(hear(&mut service.output).unwrap(), Heard::Busy(1));
        send(&mut service.input, &Request::Stop { id: 1 }, &[]).unwrap();
        assert_eq!(service.result(), (1, Err(Problem::Stopped)));
        service.ask(2, 1);
        assert!(service.result().1.is_ok());
    }

    #[test]
    fn nobody_is_left_when_the_input_ends() {
        let mut service = Service::new(|| Some(Slow), LONG);
        service.ask(1, 2);
        assert_eq!(hear(&mut service.output).unwrap(), Heard::Busy(1));
        drop(service.input);
        service.thread.join().unwrap().unwrap();
    }

    #[test]
    fn ends_when_nobody_asks_any_more() {
        let service = Service::new(|| Some(Slow), Duration::from_millis(20));
        service.thread.join().unwrap().unwrap();
    }

    #[test]
    fn tries_again_to_make_the_engine() {
        let mut times = 0;
        let open = move || {
            times += 1;
            (times > 2).then_some(Slow)
        };
        let mut service = Service::new(open, LONG);
        service.ask(1, 1);
        assert_eq!(service.result(), (1, Err(Problem::Failed)));
        service.ask(2, 1);
        assert!(service.result().1.is_ok());
    }

    #[test]
    fn there_is_no_answer_to_something_that_is_no_request() {
        for strange in ["hello\n", "{\"type\":\"read\"}\n"] {
            let mut service = Service::new(|| Some(Slow), LONG);
            service.input.write_all(strange.as_bytes()).unwrap();
            assert_eq!(hear(&mut service.output).unwrap(), Heard::Ended, "{strange}");
        }
    }
}
