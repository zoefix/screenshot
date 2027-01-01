//! Everything that pictures go through between the screen and the file: the converter, the few that go back and forth,
//! and an encoder that has shown what it can do.

use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use screenshot_recording::Codec;
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;
use windows::Win32::Media::MediaFoundation::IMFActivate;

use crate::attempts::{Attempt, Place, attempts};
use crate::clock::SECOND;
use crate::failure::{Failure, Outcome};
use crate::film::{Parameters, Stream};
use crate::fitting::Area;
use crate::graphics::{Adapter, Converter, Frames, Graphics, Route};
use crate::plan::{Plan, bit_rate};
use crate::video::{Encoded, Encoder, Format, Running, encoders};

/// For an encoder the movie begins here. What comes before only shows whether it works.
const BEGINNING: i64 = 10 * SECOND;
/// So many pictures at most are spent on that. Some encoders keep a few before they hand out the first one.
const MOST_TRIALS: i64 = 16;
/// How long all of them may take.
const PATIENCE: Duration = Duration::from_secs(4);
/// From one of them to the next.
const PAUSE: Duration = Duration::from_millis(80);
/// How long somebody waits who would rather wait than lose a picture.
const LONG: Duration = Duration::from_secs(10);

/// Gets the encoded pictures with their times in the movie, on a thread of the encoder.
type Sink = Box<dyn FnMut(&[u8], i64) -> Outcome<()> + Send>;

/// Where the encoded pictures come out. Until somebody takes them, they are lost.
#[derive(Clone, Default)]
struct Outlet(Arc<Mutex<Option<Sink>>>);

impl fmt::Debug for Outlet {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Outlet")
    }
}

impl Outlet {
    fn set(&self, sink: Option<Sink>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = sink;
    }

    fn deliver(&self, picture: Encoded<'_>) -> Outcome<()> {
        match self.0.lock().unwrap_or_else(PoisonError::into_inner).as_mut() {
            Some(sink) => sink(picture.data, (picture.time - BEGINNING).max(0)),
            None => Ok(()),
        }
    }
}

#[derive(Debug)]
pub struct Engine {
    attempt: Attempt,
    /// What the encoder says about its stream, if it does so before the first picture.
    header: Option<Vec<u8>>,
    /// From one picture to the next, if there are as many as there can be.
    interval: i64,
    between_keys: i64,
    last_key: Option<i64>,
    /// A picture of the movie that stands for itself has come out. Nobody can show any before that.
    has_begun: Arc<AtomicBool>,
    converter: Converter,
    frames: Frames,
    outlet: Outlet,
    running: Running,
}

impl Engine {
    /// Finds the best encoder that can really do it. `between_keys` is how many seconds may pass from one picture that
    /// stands for itself to the next.
    pub fn start(plan: &Plan, graphics: &Graphics, between_keys: u32) -> Outcome<Self> {
        let mut last = None;
        for attempt in attempts(plan.codec, plan.size, plan.rate, !graphics.is_software()) {
            match Self::attempt(attempt, plan, graphics, between_keys) {
                Ok(engine) => return Ok(engine),
                Err(failure) => last = Some(failure),
            }
        }
        Err(last.unwrap_or_else(|| Failure::new("look for encoders", "there is none")))
    }

    /// Goes through the encoders that there are in one place.
    pub fn attempt(attempt: Attempt, plan: &Plan, graphics: &Graphics, between_keys: u32) -> Outcome<Self> {
        let (adapters, route): (Vec<Option<Adapter>>, _) = match attempt.place {
            Place::ThisCard => (graphics.adapter().cloned().into_iter().map(Some).collect(), Route::Card),
            Place::OtherCard => {
                let others = Adapter::all()?.into_iter().filter(|adapter| Some(adapter) != graphics.adapter());
                (others.map(Some).collect(), Route::Memory)
            }
            Place::Processor => (vec![None], Route::Memory),
        };
        let mut last = None;
        for adapter in adapters {
            for source in encoders(attempt.codec, adapter.as_ref())? {
                match Self::open(&source, route, attempt, plan, graphics, between_keys) {
                    Ok(engine) => return Ok(engine),
                    Err(failure) => last = Some(failure),
                }
            }
        }
        Err(last.unwrap_or_else(|| Failure::new("look for encoders", "there is none")))
    }

    fn open(
        source: &IMFActivate,
        route: Route,
        attempt: Attempt,
        plan: &Plan,
        graphics: &Graphics,
        between_keys: u32,
    ) -> Outcome<Self> {
        let Attempt { codec, size, .. } = attempt;
        let usual = || bit_rate(codec, size, plan.rate);
        let bit_rate = plan.bit_rate.unwrap_or_else(usual);
        let format = Format { codec, size, rate: plan.rate, bit_rate, between_keys };
        let open = || Encoder::open(source, &format, (route == Route::Card).then_some(&graphics.manager));
        let encoder = open()?;
        let (outlet, header) = (Outlet::default(), encoder.header());
        let (sender, trials) = mpsc::channel();
        let has_begun = Arc::new(AtomicBool::new(false));
        let deliver = {
            let (outlet, has_begun, parameters) = (outlet.clone(), has_begun.clone(), Parameters::new(codec));
            move |picture: Encoded<'_>| {
                if picture.time < BEGINNING / 2 {
                    // Nobody listens any more after the first one.
                    let _ = sender.send(());
                    return Ok(());
                }
                if !has_begun.load(Ordering::Relaxed) && parameters.is_key(picture.data) {
                    has_begun.store(true, Ordering::Relaxed);
                }
                outlet.deliver(picture)
            }
        };
        let mut engine = Self {
            attempt,
            header,
            interval: SECOND / i64::from(plan.rate),
            between_keys: i64::from(between_keys) * SECOND,
            last_key: None,
            has_begun,
            converter: Converter::new(graphics, route, plan.source, size, plan.rate)?,
            frames: Frames::new(graphics, route, size)?,
            outlet,
            running: Running::start(encoder, Box::new(deliver.clone()))?,
        };
        engine.prove(&trials)?;
        if attempt.place == Place::Processor {
            // That of the system does not begin anew when it is asked to, but only some pictures later, and nobody could
            // show those. Another one costs next to nothing, but the system hands out the same as long as it is there.
            engine.running.stop();
            engine.running = Running::start(open()?, Box::new(deliver))?;
        }
        Ok(engine)
    }

    /// Only an encoder that has really delivered a picture counts. Some promise more than they can do. What is in the
    /// pictures does not matter.
    fn prove(&self, trials: &Receiver<()>) -> Outcome<()> {
        let (start, mut count) = (Instant::now(), 0);
        while start.elapsed() < PATIENCE {
            if count < MOST_TRIALS
                && let Some(number) = self.frames.take(Duration::ZERO)
            {
                let picture = self.frames.sample(number, count * self.interval, self.interval)?;
                self.running.add(picture, count == 0)?;
                count += 1;
            }
            match trials.recv_timeout(PAUSE) {
                Ok(()) => return Ok(()),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
        }
        Err(self.running.failure().unwrap_or_else(|| Failure::new("encode", "nothing has come out")))
    }

    pub fn size(&self) -> (u32, u32) {
        self.attempt.size
    }

    /// Without the help of a graphics card.
    pub fn is_slow(&self) -> bool {
        self.attempt.place == Place::Processor
    }

    /// What becomes a part of the file about the pictures.
    pub fn stream(&self) -> Stream {
        let Attempt { codec, size, .. } = self.attempt;
        Stream { parameters: Parameters::new(codec), header: self.header.clone(), size }
    }

    /// From now on encoded pictures go here.
    pub fn connect(&self, sink: impl FnMut(&[u8], i64) -> Outcome<()> + Send + 'static) {
        self.outlet.set(Some(Box::new(sink)));
    }

    /// Returns false if there was no room, and nobody wanted to wait. `is_key` asks for a picture that stands for
    /// itself before it is time for one.
    pub fn add(
        &mut self,
        picture: &ID3D11Texture2D,
        part: Area,
        time: i64,
        waits: bool,
        is_key: bool,
    ) -> Outcome<bool> {
        let Some(number) = self.frames.take(if waits { LONG } else { Duration::ZERO }) else {
            return match self.running.failure() {
                Some(failure) => Err(failure),
                None if waits => Err(Failure::new("encode", "the encoder does not give any picture back")),
                None => Ok(false),
            };
        };
        self.converter.convert(picture, part, self.frames.picture(number))?;
        let is_time = self.last_key.is_none_or(|last| time - last >= self.between_keys);
        let is_key = is_key || is_time || !self.has_begun.load(Ordering::Relaxed);
        let sample = self.frames.sample(number, BEGINNING + time, self.interval)?;
        self.running.add(sample, is_key)?;
        if is_key {
            self.last_key = Some(time);
        }
        Ok(true)
    }

    /// Waits until everything is encoded and has gone to where it belongs.
    pub fn finish(self) -> Outcome<()> {
        let Self { running, outlet, .. } = self;
        let result = running.finish();
        outlet.set(None);
        result
    }
}

/// Whether an encoder can do this, without making anything smaller.
pub fn can_encode(codec: Codec, size: (u32, u32), rate: u32, graphics: &Graphics) -> bool {
    let plan = Plan { codec, source: size, size, rate, bit_rate: None, sounds: 0 };
    let is_wanted = |attempt: &Attempt| attempt.codec == codec && attempt.size == size;
    plan.check().is_ok()
        && attempts(codec, size, rate, !graphics.is_software())
            .into_iter()
            .filter(is_wanted)
            .any(|attempt| Engine::attempt(attempt, &plan, graphics, 2).is_ok())
}
