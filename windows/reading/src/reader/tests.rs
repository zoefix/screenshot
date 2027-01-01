//! Everything but the process: a thread stands for it, and talks over the same pipes.

use std::io::{self, BufReader};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::thread::{self, sleep};
use std::time::{Duration, Instant};

use screenshot_settings::read_message;

use super::client::{Client, Ticket};
use super::message::{Request, Urgency};
use super::office::Limits;
use super::picture::Picture;
use super::program::{Launch, Program, Talk, Tell};
use super::service::{Engine, Waiting, serve};
use crate::reading::{Problem, Reading};

/// What happens to a picture goes by its width.
const AT_ONCE: u32 = 1;
/// It takes until somebody stops it.
const ENDLESS: u32 = 2;
/// Nothing is heard for a while, whatever anybody wants.
const SILENT: u32 = 3;
/// The answer is about another picture.
const MIXED_UP: u32 = 4;

const LONG: Duration = Duration::from_secs(60);

struct Actor;

impl Engine for Actor {
    fn read(&mut self, picture: Picture, _: Urgency, waiting: &Waiting<'_>) -> Result<Reading, Problem> {
        match picture.width() {
            ENDLESS => loop {
                waiting.check()?;
                sleep(Duration::from_millis(1));
            },
            SILENT => sleep(Duration::from_millis(400)),
            _ => {}
        }
        let width = if picture.width() == MIXED_UP { 1 } else { picture.width() };
        Ok(Reading { width, height: 1, scale: 1.0, ..Reading::default() })
    }
}

/// Counts how many programs there have been, and how many of them have ended.
#[derive(Default, Clone)]
struct Stage {
    starts: Arc<AtomicU32>,
    ends: Arc<AtomicU32>,
    /// So many of the first ones end at their first picture.
    deaths: u32,
}

struct Pretended(Talk);

impl Program for Pretended {
    fn say(&self, request: Request, picture: Option<Arc<Picture>>) {
        self.0.say(request, picture);
    }
}

impl Launch for Stage {
    fn launch(&self, tell: Tell) -> io::Result<Box<dyn Program>> {
        let is_mortal = self.starts.fetch_add(1, Ordering::SeqCst) < self.deaths;
        let ((their_input, input), (output, their_output)) = (io::pipe()?, io::pipe()?);
        let ends = Arc::clone(&self.ends);
        thread::spawn(move || {
            let mut their_input = BufReader::new(their_input);
            if is_mortal {
                let _ = read_message::<Request>(&mut their_input);
                drop(their_output);
            } else {
                let _ = serve(their_input, their_output, || Some(Actor), LONG);
            }
            ends.fetch_add(1, Ordering::SeqCst);
        });
        Ok(Box::new(Pretended(Talk::new(input, output, tell))))
    }
}

impl Stage {
    fn client(&self, limits: Limits) -> Client {
        Client::with(Box::new(self.clone()), limits)
    }

    fn starts(&self) -> u32 {
        self.starts.load(Ordering::SeqCst)
    }

    /// The program has to be gone soon.
    fn wait_for_end(&self, count: u32) {
        let start = Instant::now();
        while self.ends.load(Ordering::SeqCst) < count {
            assert!(start.elapsed() < Duration::from_secs(30), "the program does not end");
            sleep(Duration::from_millis(2));
        }
    }
}

/// None of these matters, unless a test says so.
fn limits() -> Limits {
    Limits { rest: LONG, wish: LONG, background: LONG, farewell: LONG }
}

fn picture(width: u32) -> Picture {
    Picture::new(width, 1, 1.0, vec![0; width as usize * 4]).unwrap()
}

type Answers = Receiver<Result<Reading, Problem>>;

fn ask(client: &Client, width: u32, urgency: Urgency) -> (Ticket, Answers) {
    let (sender, answers) = mpsc::channel();
    let tell = move |result| {
        let _ = sender.send(result);
    };
    (client.read(picture(width), urgency, tell), answers)
}

fn wish(client: &Client, width: u32) -> Answers {
    ask(client, width, Urgency::Wish).1
}

/// The width of the picture that was read.
fn answer(answers: &Answers) -> Result<u32, Problem> {
    answers.recv_timeout(Duration::from_secs(30)).expect("everybody gets an answer").map(|reading| reading.width)
}

#[test]
fn one_program_reads_everything() {
    let stage = Stage::default();
    let client = stage.client(limits());
    let all: Vec<Answers> = (10..20).map(|width| wish(&client, width)).collect();
    for (width, answers) in (10..).zip(&all) {
        assert_eq!(answer(answers), Ok(width));
    }
    assert_eq!(answer(&wish(&client, AT_ONCE)), Ok(1));
    assert_eq!(stage.starts(), 1);
}

#[test]
fn ends_after_the_last_picture_and_comes_back_for_the_next_one() {
    let stage = Stage::default();
    let client = stage.client(Limits { rest: Duration::from_millis(30), ..limits() });
    assert!(answer(&wish(&client, AT_ONCE)).is_ok());
    stage.wait_for_end(1);
    assert!(answer(&wish(&client, AT_ONCE)).is_ok());
    assert_eq!(stage.starts(), 2);
    // Somebody who only wanted to be quick does not keep it either.
    stage.wait_for_end(2);
    client.prepare();
    stage.wait_for_end(3);
}

#[test]
fn starts_anew_when_it_has_died() {
    let stage = Stage { deaths: 1, ..Stage::default() };
    let client = stage.client(limits());
    assert!(answer(&wish(&client, AT_ONCE)).is_ok());
    assert_eq!(stage.starts(), 2);
}

#[test]
fn gives_up_on_a_picture_that_ends_every_program() {
    let stage = Stage { deaths: 2, ..Stage::default() };
    let client = stage.client(limits());
    let (first, second) = (wish(&client, 10), wish(&client, 20));
    assert_eq!(answer(&first), Err(Problem::Failed));
    assert!(answer(&second).is_ok());
    assert_eq!(stage.starts(), 3);
}

#[test]
fn nobody_waits_forever() {
    let stage = Stage::default();
    let client = stage.client(Limits { wish: Duration::from_millis(50), ..limits() });
    assert_eq!(answer(&wish(&client, SILENT)), Err(Problem::Late));
}

#[test]
fn an_answer_about_another_picture_is_none() {
    let client = Stage::default().client(limits());
    assert_eq!(answer(&wish(&client, MIXED_UP)), Err(Problem::Failed));
}

#[test]
fn stops_in_the_middle_for_the_next_one() {
    let stage = Stage::default();
    let client = stage.client(limits());
    let (current, first) = ask(&client, ENDLESS, Urgency::Wish);
    let (waiting, second) = ask(&client, 9 * ENDLESS, Urgency::Wish);
    client.stop(waiting);
    assert_eq!(answer(&second), Err(Problem::Stopped));
    client.stop(current);
    assert_eq!(answer(&first), Err(Problem::Stopped));
    assert!(answer(&wish(&client, AT_ONCE)).is_ok());
    assert_eq!(stage.starts(), 1);
    // Too late, and there is nothing to stop.
    client.stop(current);
    assert!(answer(&wish(&client, AT_ONCE)).is_ok());
}

#[test]
fn a_program_that_does_not_stop_is_ended() {
    let stage = Stage::default();
    let client = stage.client(Limits { farewell: Duration::from_millis(20), ..limits() });
    let (ticket, answers) = ask(&client, SILENT, Urgency::Wish);
    client.stop(ticket);
    assert_eq!(answer(&answers), Err(Problem::Stopped));
    assert!(answer(&wish(&client, AT_ONCE)).is_ok());
    assert!(stage.starts() <= 2);
}

#[test]
fn what_nobody_waits_for_makes_way() {
    let stage = Stage::default();
    let client = stage.client(limits());
    let (background, endless) = ask(&client, ENDLESS, Urgency::Background);
    assert!(answer(&wish(&client, AT_ONCE)).is_ok());
    assert!(answer(&wish(&client, 7)).is_ok());
    // It is not forgotten, and goes on as soon as there is time.
    assert!(endless.try_recv().is_err());
    client.stop(background);
    assert_eq!(answer(&endless), Err(Problem::Stopped));
    assert_eq!(stage.starts(), 1);
}

#[test]
fn everybody_hears_that_it_closes() {
    let stage = Stage::default();
    let client = stage.client(limits());
    let all = [wish(&client, ENDLESS), wish(&client, 10), ask(&client, 11, Urgency::Background).1];
    client.close();
    for answers in &all {
        assert_eq!(answer(answers), Err(Problem::Stopped));
    }
    stage.wait_for_end(stage.starts());
    assert!(answer(&wish(&client, AT_ONCE)).is_ok());
}

#[test]
fn a_program_that_is_not_there_is_an_error() {
    let client = Client::at("/nowhere/screenshot-reader".as_ref());
    assert_eq!(answer(&wish(&client, AT_ONCE)), Err(Problem::Failed));
}
