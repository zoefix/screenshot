//! What `screenshot-reader.exe --translate` does: it answers requests for as long as somebody can ask.

use std::io::{self, BufRead, Write};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Mutex, MutexGuard, PoisonError, TryLockError};
use std::thread::{self, ScopedJoinHandle};
use std::time::Duration;

use screenshot_reading::{Picture, Problem};
use screenshot_translation::{Answer, GoOn, LetterJob, ModelAccess, Request, TranslateJob, listen, send};

use crate::checked::is_access;
use crate::errand::Errand;
use crate::model::{Heard, Helper, check};
use crate::stop::Stop;
use crate::tools::{Reader, Tools};
use crate::translate::{letter, translate};

/// How often somebody asks whether it is their turn.
const MOMENT: Duration = Duration::from_millis(20);

/// Something that somebody waits for, on a thread of its own.
struct Ongoing<'scope> {
    id: u32,
    stop: Stop,
    /// Leads to those who talk with the assistant of a translation.
    assistant: Sender<Heard>,
    thread: ScopedJoinHandle<'scope, ()>,
}

/// What somebody wants.
enum Order {
    Translate(Picture, Box<TranslateJob>),
    Letter(Picture, Box<LetterJob>),
    Check(Box<ModelAccess>),
    /// Something that cannot be.
    Nonsense(Problem),
}

/// Answers everything that comes in. Every request works by itself, so a new one never waits for one that nobody needs
/// any more. Everything ends with the input.
pub fn serve(input: &mut impl BufRead, output: &mut (impl Write + Send), tools: &Tools<'_>) -> io::Result<()> {
    let (output, turn) = (Mutex::new(output), Mutex::new(()));
    let say = |answer: &Answer, pixels: &[u8]| {
        // Whoever does not hear this does not hear anything else either, and ends this program.
        let _ = send(&mut **lock(&output), answer, pixels);
    };
    // Whoever waits for their turn can still be stopped.
    let read: Reader<'_> = &|picture: &Picture, go_on: GoOn<'_>| {
        let _turn = loop {
            match turn.try_lock() {
                Ok(turn) => break turn,
                Err(TryLockError::Poisoned(turn)) => break turn.into_inner(),
                Err(TryLockError::WouldBlock) => go_on()?,
            }
            thread::sleep(MOMENT);
        };
        (tools.read)(picture, go_on)
    };
    let (say, tools) = (&say, &Tools { read, ..*tools });
    thread::scope(|scope| {
        let mut all: Vec<Ongoing<'_>> = Vec::new();
        let result = loop {
            let (request, pixels) = match listen(input) {
                Ok(Some(next)) => next,
                Ok(None) => break Ok(()),
                // What comes next is no request, whatever it looks like.
                Err(error) => break Err(error),
            };
            all.retain(|one| !one.thread.is_finished());
            let (id, order) = match request {
                Request::Translate { id, width, height, job } => {
                    let picture = Picture::new(width, height, job.scale, pixels);
                    (id, picture.map_or(Order::Nonsense(Problem::Picture), |picture| Order::Translate(picture, job)))
                }
                Request::Letter { id, width, height, job } => {
                    let picture = Picture::new(width, height, job.scale, pixels);
                    (id, picture.map_or(Order::Nonsense(Problem::Picture), |picture| Order::Letter(picture, job)))
                }
                Request::Check { id, access } => (id, Order::Check(access)),
                Request::Heard { id, line } => {
                    let heard = || line.clone().map_or(Heard::End, Heard::Line);
                    all.iter().filter(|one| one.id == id).for_each(|one| drop(one.assistant.send(heard())));
                    continue;
                }
                Request::Stop { id } => {
                    all.iter().filter(|one| one.id == id).for_each(|one| one.stop.end());
                    continue;
                }
            };
            let errand = Errand::new(id, say);
            let (stop, (assistant, inbox)) = (errand.stop().clone(), mpsc::channel());
            let bell = assistant.clone();
            let thread = scope.spawn(move || {
                let work = || order.done(tools, &errand, bell, inbox);
                let answer = catch_unwind(AssertUnwindSafe(work)).unwrap_or(Err(Problem::Failed));
                let answer = answer.unwrap_or_else(|problem| {
                    // Whatever has gone wrong once nobody waits any more, that is the reason.
                    let problem = if errand.stop().is_over() { Problem::Stopped } else { problem };
                    Answer::Failed { id, problem }
                });
                say(&answer, &[]);
            });
            all.push(Ongoing { id, stop, assistant, thread });
        };
        // Nobody is there any more.
        all.iter().for_each(|one| one.stop.end());
        result
    })
}

impl Order {
    /// The last answer.
    fn done(
        self,
        tools: &Tools<'_>,
        errand: &Errand<'_>,
        bell: Sender<Heard>,
        inbox: Receiver<Heard>,
    ) -> Result<Answer, Problem> {
        let id = errand.id();
        let outcome = match self {
            Self::Translate(picture, job) => {
                let tell = |line: String| errand.say(&Answer::Tell { id, line });
                let helper = Helper::new(&tell, bell, inbox);
                translate(&picture, &job, job.assistant.as_ref().map(|_| &helper), tools, errand)?
            }
            Self::Letter(picture, job) => letter(&picture, &job, tools, errand)?,
            Self::Check(access) => {
                if !is_access(&access) {
                    return Err(Problem::Failed);
                }
                let check = check(&access, tools.web, tools.jpeg, errand.stop());
                errand.go_on()?;
                return Ok(Answer::Checked { id, check });
            }
            Self::Nonsense(problem) => return Err(problem),
        };
        Ok(Answer::Done { id, outcome })
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[cfg(test)]
mod tests;
