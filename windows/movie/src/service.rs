//! The conversation with whoever wants something of a movie. Every request gets one answer, and while something is
//! being made somebody listens whether it is still wanted.

use std::io::{self, BufRead, ErrorKind, Write};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender};
use std::thread;
use std::time::{Duration, Instant};

#[cfg(not(windows))]
use screenshot_recording::Problem;
use screenshot_recording::{FromExport, MovieAbout, MovieJob, ToExport};
use screenshot_settings::{read_message, write_message};

use crate::strip::{self, Strip};
use crate::trouble::Trouble;

/// Nobody can see more often than that how far something has come.
const PACE: Duration = Duration::from_millis(80);

/// What somebody wants to have made of a movie.
#[derive(Debug, Clone, Copy)]
pub struct Order<'a> {
    pub source: &'a Path,
    pub job: &'a MovieJob,
    /// The file with the picture behind everything, if the look has one.
    pub picture: Option<&'a Path>,
}

/// A file that is finished.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Made {
    pub bytes: u64,
    /// Of its pictures. Nothing for a sound.
    pub size: (u32, u32),
    pub seconds: f64,
}

/// Whoever opens movies and makes other files of them.
pub trait Maker {
    /// What there is to know of a movie, and small pictures of it.
    fn open(&mut self, source: &Path, strip: strip::Size, wish: &Wish<'_>) -> Result<(MovieAbout, Strip), Trouble>;

    /// `tell` hears how far it has come, from 0 to 1. If this fails, there is no file.
    fn export(
        &mut self,
        order: &Order<'_>,
        target: &Path,
        wish: &Wish<'_>,
        tell: &mut dyn FnMut(f64),
    ) -> Result<Made, Trouble>;

    /// How many bytes the same would become.
    fn estimate(&mut self, order: &Order<'_>, wish: &Wish<'_>) -> Result<u64, Trouble>;
}

/// Somebody who waits for something. Has to be asked again and again.
#[derive(Debug)]
pub struct Wish<'a> {
    number: u64,
    /// Up to this one nobody waits for any request any more.
    gone: &'a AtomicU64,
}

impl Wish<'_> {
    pub fn check(&self) -> Result<(), Trouble> {
        if self.gone.load(Ordering::Relaxed) >= self.number { Err(Trouble::Unwanted) } else { Ok(()) }
    }
}

/// On systems that the app does not run on.
#[cfg(not(windows))]
#[derive(Debug)]
pub struct Nobody;

#[cfg(not(windows))]
impl Maker for Nobody {
    fn open(&mut self, _: &Path, _: strip::Size, _: &Wish<'_>) -> Result<(MovieAbout, Strip), Trouble> {
        Err(Trouble::Other(Problem::NoMedia))
    }

    fn export(&mut self, _: &Order<'_>, _: &Path, _: &Wish<'_>, _: &mut dyn FnMut(f64)) -> Result<Made, Trouble> {
        Err(Trouble::Other(Problem::NoMedia))
    }

    fn estimate(&mut self, _: &Order<'_>, _: &Wish<'_>) -> Result<u64, Trouble> {
        Err(Trouble::Other(Problem::NoMedia))
    }
}

/// Answers one request after the other until there are no more.
pub fn serve(input: &mut (impl BufRead + Send), output: &mut impl Write, maker: &mut impl Maker) -> io::Result<()> {
    let gone = &AtomicU64::new(0);
    let (sender, requests) = mpsc::channel();
    thread::scope(|scope| {
        scope.spawn(move || listen(input, &sender, gone));
        requests.into_iter().try_for_each(|(number, request)| answer(request, output, maker, &Wish { number, gone }))
    })
}

/// Hands on what comes in, also while something is being made. When nothing more comes, nobody waits for anything.
fn listen(input: &mut impl BufRead, requests: &Sender<(u64, Option<ToExport>)>, gone: &AtomicU64) {
    let mut count = 0;
    loop {
        let request = match read_message(input) {
            // Everything that was asked for so far, and nothing that is still to come.
            Ok(Some(ToExport::Cancel)) => {
                gone.store(count, Ordering::Relaxed);
                continue;
            }
            Ok(Some(request)) => Some(request),
            Err(error) if matches!(error.kind(), ErrorKind::InvalidData | ErrorKind::UnexpectedEof) => None,
            Ok(None) | Err(_) => break,
        };
        count += 1;
        if requests.send((count, request)).is_err() {
            break;
        }
    }
    gone.store(u64::MAX, Ordering::Relaxed);
}

/// `request` is nothing when it has made no sense.
fn answer(
    request: Option<ToExport>,
    output: &mut impl Write,
    maker: &mut impl Maker,
    wish: &Wish<'_>,
) -> io::Result<()> {
    let answer = match (wish.check(), request) {
        (Err(trouble), _) => trouble.answer(),
        (_, Some(ToExport::Open { source, strip })) => match maker.open(&source, strip, wish) {
            Ok((movie, strip)) => {
                write_message(output, &FromExport::About { movie, strip: strip.size })?;
                output.write_all(&strip.pixels)?;
                return output.flush();
            }
            Err(trouble) => trouble.answer(),
        },
        (_, Some(ToExport::Export { source, target, job, picture })) => {
            let order = Order { source: &source, job: &job, picture: picture.as_deref() };
            let mut told: Option<Instant> = None;
            let mut tell = |share: f64| {
                if share.is_finite() && told.is_none_or(|told| told.elapsed() >= PACE) {
                    told = Some(Instant::now());
                    // Whoever does not hear this does not hear the result either, and that is an error.
                    let _ = write_message(output, &FromExport::Progress { share: share.clamp(0.0, 1.0) });
                }
            };
            match maker.export(&order, &target, wish, &mut tell) {
                Ok(Made { bytes, size: (width, height), seconds }) => {
                    FromExport::Done { bytes, width, height, seconds }
                }
                Err(trouble) => trouble.answer(),
            }
        }
        (_, Some(ToExport::Estimate { source, job, picture })) => {
            let order = Order { source: &source, job: &job, picture: picture.as_deref() };
            match maker.estimate(&order, wish) {
                Ok(bytes) => FromExport::Estimated { bytes },
                Err(trouble) => trouble.answer(),
            }
        }
        (_, Some(ToExport::Cancel) | None) => Trouble::new("the request makes no sense").answer(),
    };
    write_message(output, &answer)
}

#[cfg(test)]
mod tests {
    use std::io::{BufReader, PipeReader, PipeWriter, Read};
    use std::path::PathBuf;
    use std::thread::{JoinHandle, sleep};

    use screenshot_recording::{MovieFormat, Problem, Sound};

    use super::*;

    /// Takes forever for a movie that is called so, and no time for all others.
    struct Pretended;

    impl Pretended {
        fn work(source: &Path, wish: &Wish<'_>, tell: &mut dyn FnMut(f64)) -> Result<(), Trouble> {
            while source == Path::new("forever") {
                tell(0.5);
                wish.check()?;
                sleep(Duration::from_millis(1));
            }
            if source == Path::new("broken") { Err(Trouble::TooLarge(7)) } else { Ok(()) }
        }
    }

    impl Maker for Pretended {
        fn open(&mut self, source: &Path, strip: strip::Size, wish: &Wish<'_>) -> Result<(MovieAbout, Strip), Trouble> {
            Self::work(source, wish, &mut |_| {})?;
            let sounds = vec![Sound::System];
            let about =
                MovieAbout { seconds: 2.5, width: 64, height: 32, rate: 30.0, bytes: 9, sounds, has_card: true };
            // Whatever these bytes look like, they are no message.
            Ok((about, Strip { size: strip, pixels: b"\n{}\n".repeat((strip.0 * strip.1 * strip.2) as usize) }))
        }

        fn export(
            &mut self,
            order: &Order<'_>,
            _: &Path,
            wish: &Wish<'_>,
            tell: &mut dyn FnMut(f64),
        ) -> Result<Made, Trouble> {
            tell(f64::NAN);
            Self::work(order.source, wish, tell)?;
            Ok(Made { bytes: 5, size: (6, 4), seconds: order.job.speed })
        }

        fn estimate(&mut self, order: &Order<'_>, wish: &Wish<'_>) -> Result<u64, Trouble> {
            Self::work(order.source, wish, &mut |_| {}).map(|()| 12)
        }
    }

    struct Service {
        input: PipeWriter,
        output: BufReader<PipeReader>,
        thread: JoinHandle<io::Result<()>>,
    }

    impl Service {
        fn new() -> Self {
            let ((their_input, input), (output, mut their_output)) = (io::pipe().unwrap(), io::pipe().unwrap());
            let thread =
                thread::spawn(move || serve(&mut BufReader::new(their_input), &mut their_output, &mut Pretended));
            Self { input, output: BufReader::new(output), thread }
        }

        fn ask(&mut self, request: &ToExport) {
            write_message(&mut self.input, request).unwrap();
        }

        fn hear(&mut self) -> FromExport {
            read_message(&mut self.output).unwrap().unwrap()
        }

        /// Without what comes before it.
        fn result(&mut self) -> FromExport {
            loop {
                match self.hear() {
                    FromExport::Progress { .. } => {}
                    result => return result,
                }
            }
        }
    }

    fn export(source: &str) -> ToExport {
        let job = MovieJob { speed: 1.5, ..MovieJob::new(MovieFormat::Gif) };
        ToExport::Export { source: source.into(), target: PathBuf::from("new"), job, picture: None }
    }

    fn estimate(source: &str) -> ToExport {
        ToExport::Estimate { source: source.into(), job: MovieJob::new(MovieFormat::Gif), picture: None }
    }

    const UNWANTED: FromExport = FromExport::Failed { problem: Problem::Nothing, smallest: None };
    const DONE: FromExport = FromExport::Done { bytes: 5, width: 6, height: 4, seconds: 1.5 };

    #[test]
    fn answers_one_after_the_other_and_ends_with_the_input() {
        let mut service = Service::new();
        service.ask(&export("movie"));
        service.ask(&ToExport::Open { source: "movie".into(), strip: (2, 1, 3) });
        service.ask(&estimate("movie"));
        service.ask(&estimate("broken"));
        assert_eq!(service.hear(), DONE);
        let FromExport::About { movie, strip } = service.hear() else { panic!("it does not open") };
        assert_eq!((movie.seconds, strip), (2.5, (2, 1, 3)));
        let mut pixels = [0; 24];
        service.output.read_exact(&mut pixels).unwrap();
        assert_eq!(pixels, b"\n{}\n\n{}\n\n{}\n\n{}\n\n{}\n\n{}\n"[..]);
        assert_eq!(service.hear(), FromExport::Estimated { bytes: 12 });
        assert!(matches!(service.hear(), FromExport::Failed { smallest: Some(7), .. }));
        drop(service.input);
        service.thread.join().unwrap().unwrap();
    }

    #[test]
    fn stops_in_the_middle_and_goes_on_with_the_next_one() {
        let mut service = Service::new();
        service.ask(&export("forever"));
        assert_eq!(service.hear(), FromExport::Progress { share: 0.5 });
        // These two were asked for before, so nobody wants them either.
        service.ask(&estimate("forever"));
        service.ask(&export("movie"));
        service.ask(&ToExport::Cancel);
        service.ask(&export("movie"));
        let answers: Vec<FromExport> = (0..4).map(|_| service.result()).collect();
        assert_eq!(answers, [UNWANTED, UNWANTED, UNWANTED, DONE]);
        // Nothing is being made, so there is nothing to answer.
        service.ask(&ToExport::Cancel);
        service.ask(&estimate("movie"));
        assert_eq!(service.hear(), FromExport::Estimated { bytes: 12 });
    }

    #[test]
    fn nobody_is_left_when_the_input_ends() {
        let mut service = Service::new();
        service.ask(&export("forever"));
        assert_eq!(service.hear(), FromExport::Progress { share: 0.5 });
        drop(service.input);
        service.thread.join().unwrap().unwrap();
    }

    /// The program with the windows reads the same files in its tests, and it writes the looks by itself.
    #[test]
    fn both_sides_mean_the_same() {
        let (requests, answers) =
            (include_str!("../fixtures/to-export.jsonl"), include_str!("../fixtures/from-export.jsonl"));
        let (mut lines, mut written) = (requests.as_bytes(), Vec::new());
        while let Some(request) = read_message::<ToExport>(&mut lines).unwrap() {
            write_message(&mut written, &request).unwrap();
        }
        assert_eq!(String::from_utf8(written).unwrap(), requests);
        let (mut lines, mut written) = (answers.as_bytes(), Vec::new());
        while let Some(answer) = read_message::<FromExport>(&mut lines).unwrap() {
            write_message(&mut written, &answer).unwrap();
        }
        assert_eq!(String::from_utf8(written).unwrap(), answers);
    }

    #[test]
    fn nonsense_gets_an_answer_as_well() {
        let mut service = Service::new();
        service.input.write_all(b"hello\n{\"type\":\"open\"}\n").unwrap();
        service.ask(&estimate("movie"));
        for _ in 0..2 {
            assert!(matches!(service.hear(), FromExport::Failed { problem: Problem::Other { .. }, smallest: None }));
        }
        assert_eq!(service.hear(), FromExport::Estimated { bytes: 12 });
    }
}
