//! Starts the program that asks assistants such as Codex, and passes on what it is told and what it says. What that is
//! about is none of the business of this program.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use std::{env, fmt, thread};

use screenshot_translation::{Assistant, AssistantChoice, AssistantReport};

const NAME: &str = if cfg!(windows) { "screenshot-assistants.exe" } else { "screenshot-assistants" };
/// Of a line that it says, in bytes, and how many of them wait for somebody who listens.
const LONGEST: u64 = 2 << 20;
const MOST_LINES: usize = 64;
/// How long it may take to tidy up when nobody asks it anything any more.
const FAREWELL: Duration = Duration::from_secs(5);
/// How long one that was made ready waits for somebody who needs it.
const PATIENCE: Duration = Duration::from_secs(45);
/// How long it may look at all assistants. Each of them is started for a moment.
const LOOK: Duration = Duration::from_secs(30);

type Tell = Box<dyn Fn(Option<String>) + Send>;

/// Gets everything that it says. None stands for the end.
enum Ear {
    /// Nobody listens yet.
    Keeps(Vec<Option<String>>),
    Tells(Tell),
}

/// One run of it for one assistant. It ends with this.
pub struct Conversation {
    /// None only while it is being dropped, like the program.
    questions: Option<Sender<String>>,
    child: Option<Child>,
    ear: Arc<Mutex<Ear>>,
}

impl fmt::Debug for Conversation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Conversation").finish_non_exhaustive()
    }
}

fn open<T>(lock: &Mutex<T>) -> MutexGuard<'_, T> {
    lock.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The one next to this program. It appears nowhere on the screen.
fn program(arguments: &[&str]) -> io::Result<Command> {
    let path = env::current_exe()?.with_file_name(NAME);
    let mut command = Command::new(&path);
    command.args(arguments);
    if let Some(folder) = path.parent() {
        command.current_dir(folder);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(windows::Win32::System::Threading::CREATE_NO_WINDOW.0);
    }
    Ok(command)
}

impl Conversation {
    fn start(choice: &AssistantChoice) -> io::Result<Self> {
        Self::run(program(&choice.arguments())?)
    }

    fn run(mut command: Command) -> io::Result<Self> {
        // It gets these two and nothing else: no other handle of this program can be inherited.
        let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn()?;
        let (input, output) = child.stdin.take().zip(child.stdout.take()).ok_or(io::ErrorKind::BrokenPipe)?;
        let (questions, waiting) = mpsc::channel();
        let ear = Arc::new(Mutex::new(Ear::Keeps(Vec::new())));
        // Both on threads of their own: a program that hangs must not keep anybody waiting.
        thread::spawn(move || write(input, &waiting));
        thread::spawn({
            let ear = ear.clone();
            move || read(output, &ear)
        });
        Ok(Self { questions: Some(questions), child: Some(child), ear })
    }

    /// Passes on a line.
    pub fn say(&self, line: String) {
        if let Some(questions) = &self.questions {
            // It has ended if nobody takes this, and that is told in another way.
            let _ = questions.send(line);
        }
    }

    /// `tell` gets every line from the beginning on, mostly on another thread, and None when it has ended.
    pub fn listen(&self, tell: impl Fn(Option<String>) + Send + 'static) {
        let mut ear = open(&self.ear);
        if let Ear::Keeps(lines) = &mut *ear {
            std::mem::take(lines).into_iter().for_each(&tell);
        }
        *ear = Ear::Tells(Box::new(tell));
    }
}

impl Drop for Conversation {
    /// The end of its input tells it to go. Somebody makes sure that it does.
    fn drop(&mut self) {
        self.questions = None;
        if let Some(child) = self.child.take() {
            thread::spawn(move || see_off(child));
        }
    }
}

fn see_off(mut child: Child) {
    let end = Instant::now() + FAREWELL;
    while Instant::now() < end {
        if !matches!(child.try_wait(), Ok(None)) {
            return;
        }
        thread::sleep(Duration::from_millis(50));
    }
    let _ = child.kill();
    let _ = child.wait();
}

fn write(mut input: impl Write, lines: &Receiver<String>) {
    for mut line in lines {
        line.push('\n');
        if input.write_all(line.as_bytes()).and_then(|()| input.flush()).is_err() {
            break;
        }
    }
}

/// A line without its end. None when there are no more, or when this one is too long or no text.
fn next_line(output: &mut impl BufRead) -> Option<String> {
    let mut line = Vec::new();
    output.by_ref().take(LONGEST).read_until(b'\n', &mut line).ok()?;
    (line.pop() == Some(b'\n')).then(|| String::from_utf8(line).ok()).flatten()
}

fn read(output: impl Read, ear: &Mutex<Ear>) {
    let mut output = BufReader::new(output);
    loop {
        let line = next_line(&mut output);
        let mut is_over = line.is_none();
        match &mut *open(ear) {
            Ear::Tells(tell) => tell(line),
            Ear::Keeps(lines) => {
                is_over |= lines.len() == MOST_LINES;
                lines.push(line.filter(|_| !is_over));
            }
        }
        if is_over {
            break;
        }
    }
}

/// Gets an assistant ready a little early, which takes about as long as somebody needs to select an area.
#[derive(Debug, Clone, Default)]
pub struct Room(Arc<Mutex<Waiting>>);

#[derive(Debug, Default)]
struct Waiting {
    guest: Option<(AssistantChoice, Conversation)>,
    /// How many there have been.
    count: u32,
}

impl Room {
    /// Somebody is probably about to need this one. Nobody has to wait for its start.
    pub fn prepare(&self, choice: AssistantChoice) {
        let room = self.clone();
        thread::spawn(move || {
            // One that is just being started counts as well, so this stays closed until it is there.
            let mut waiting = open(&room.0);
            if waiting.guest.as_ref().is_some_and(|(known, _)| *known == choice) {
                return;
            }
            let Ok(conversation) = Conversation::start(&choice) else { return };
            waiting.guest = Some((choice, conversation));
            waiting.count = waiting.count.wrapping_add(1);
            let number = waiting.count;
            drop(waiting);
            thread::sleep(PATIENCE);
            let mut waiting = open(&room.0);
            if waiting.count == number {
                waiting.guest = None;
            }
        });
    }

    /// The one that is waiting if it is the right one, or else a new one.
    pub fn take(&self, choice: &AssistantChoice) -> io::Result<Conversation> {
        match open(&self.0).guest.take() {
            Some((known, conversation)) if known == *choice => Ok(conversation),
            _ => Conversation::start(choice),
        }
    }
}

/// What there is to know about the assistants on this computer, always in the same order. Takes a while. Nothing without
/// the program that asks them.
pub fn look() -> Vec<AssistantReport> {
    program(&["look"]).and_then(Conversation::run).map(|conversation| reports(&conversation, LOOK)).unwrap_or_default()
}

/// Goes on until it has told everything or the time is over. Whoever has asked has to stay until then.
fn reports(conversation: &Conversation, time: Duration) -> Vec<AssistantReport> {
    let (send, lines) = mpsc::channel();
    conversation.listen(move |line| drop(send.send(line)));
    let end = Instant::now() + time;
    let mut reports: Vec<AssistantReport> = Vec::new();
    while reports.len() < Assistant::ALL.len()
        && let Ok(Some(line)) = lines.recv_timeout(end.saturating_duration_since(Instant::now()))
    {
        let report: Option<AssistantReport> = serde_json::from_str(&line).ok();
        let is_new = |report: &AssistantReport| reports.iter().all(|known| known.assistant != report.assistant);
        let report = report.filter(is_new);
        reports.extend(report);
    }
    reports.sort_by_key(|report| Assistant::ALL.iter().position(|assistant| *assistant == report.assistant));
    reports
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn script(text: &str) -> Conversation {
        let mut command = Command::new("/bin/sh");
        command.args(["-c", text]);
        Conversation::run(command).unwrap()
    }

    fn lines_of(conversation: &Conversation) -> Receiver<Option<String>> {
        let (send, lines) = mpsc::channel();
        conversation.listen(move |line| drop(send.send(line)));
        lines
    }

    fn next(lines: &Receiver<Option<String>>) -> Option<String> {
        lines.recv_timeout(Duration::from_secs(20)).unwrap()
    }

    #[test]
    fn lines_go_in_both_directions() {
        let conversation = script("echo ready; while read line; do echo \"heard $line\"; done");
        // Whatever is said before anybody listens is not lost.
        conversation.say("one".into());
        thread::sleep(Duration::from_millis(200));
        let lines = lines_of(&conversation);
        assert_eq!(next(&lines).as_deref(), Some("ready"));
        assert_eq!(next(&lines).as_deref(), Some("heard one"));
        conversation.say("二".into());
        assert_eq!(next(&lines).as_deref(), Some("heard 二"));
    }

    #[test]
    fn the_end_is_told_once() {
        let conversation = script("echo last; exit 3");
        let lines = lines_of(&conversation);
        assert_eq!((next(&lines).as_deref(), next(&lines)), (Some("last"), None));
        conversation.say("is anybody there?".into());
        assert!(lines.recv_timeout(Duration::from_millis(200)).is_err());
    }

    #[test]
    fn it_ends_when_nobody_needs_it_any_more() {
        let conversation = script("while read line; do :; done; echo over");
        let lines = lines_of(&conversation);
        drop(conversation);
        assert_eq!((next(&lines).as_deref(), next(&lines)), (Some("over"), None));
    }

    #[test]
    fn a_line_that_never_ends_is_the_end() {
        let conversation = script("head -c 3000000 /dev/zero | tr '\\0' x; echo; echo next");
        assert_eq!(next(&lines_of(&conversation)), None);
        let mut strange = &b"\xFF\xFE\nnext\n"[..];
        assert_eq!(next_line(&mut strange), None);
    }

    #[test]
    fn every_assistant_is_told_about_once_and_in_order() {
        let conversation = script(
            r#"echo '{"assistant":"agy","trouble":"missing"}'; echo nonsense; echo '{"assistant":"codex"}'
               echo '{"assistant":"agy"}'"#,
        );
        let reports = reports(&conversation, Duration::from_secs(20));
        let assistants: Vec<_> = reports.iter().map(|report| report.assistant).collect();
        assert_eq!(assistants, [Assistant::Codex, Assistant::Agy]);
        assert!(reports[0].trouble.is_none() && reports[1].trouble.is_some());
    }

    #[test]
    fn nobody_waits_for_ever() {
        let conversation = script(r#"echo '{"assistant":"codex"}'; sleep 30"#);
        assert_eq!(reports(&conversation, Duration::from_millis(600)).len(), 1);
    }

    #[test]
    fn without_the_program_nobody_is_there() {
        assert!(look().is_empty());
        let choice = AssistantChoice { assistant: Assistant::Codex, model: String::new(), effort: String::new() };
        assert!(Room::default().take(&choice).is_err());
    }
}
