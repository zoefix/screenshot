//! A thread that does nothing but look after an encoder.

use std::collections::VecDeque;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use windows::Win32::Media::MediaFoundation::{
    IMFMediaEventGenerator, IMFSample, METransformDrainComplete, METransformHaveOutput, METransformNeedInput,
    MF_EVENT_FLAG_NONE, MF_EVENT_TYPE,
};

use super::{Encoded, Encoder};
use crate::failure::{At, Failure, Outcome};
use crate::shared::Shared;
use crate::system::{ShortWaits, Urgent};

/// An encoder that owes something and does not say anything for this long will never say anything again.
const PATIENCE: Duration = Duration::from_secs(5);

type Deliver = Box<dyn FnMut(Encoded<'_>) -> Outcome<()> + Send>;

enum Message {
    /// And whether it is to stand for itself.
    Picture(Shared<IMFSample>, bool),
    /// No more pictures.
    End,
    /// Nobody needs what is still in the encoder.
    Stop,
    /// The encoder has room for one more picture.
    Wants,
    /// The encoder is done with a picture.
    Has,
    /// The encoder has handed out everything.
    Empty,
    Failed(Failure),
}

/// An encoder at work. It stops when this goes.
#[derive(Debug)]
pub struct Running {
    messages: Sender<Message>,
    /// Nothing once it was waited for.
    worker: Option<JoinHandle<Outcome<()>>>,
    failure: Arc<Mutex<Option<Failure>>>,
}

impl Running {
    /// `deliver` gets the encoded pictures, always on the same thread.
    pub fn start(encoder: Encoder, deliver: Deliver) -> Outcome<Self> {
        let (messages, inbox) = mpsc::channel();
        let listener = match encoder.events() {
            Some(events) => {
                let messages = messages.clone();
                Some(spawn("encoder events", move || listen(&events, &messages))?)
            }
            None => None,
        };
        let failure = Arc::new(Mutex::new(None));
        let known = failure.clone();
        let worker = spawn("encoder", move || {
            let result = work(&encoder, &inbox, deliver);
            if let Err(failure) = &result {
                *known.lock().unwrap_or_else(PoisonError::into_inner) = Some(failure.clone());
                // One that has failed says nothing before it is shut down.
                encoder.shut_down();
            }
            // The encoder has to stay until nobody listens to it any more.
            if let Some(listener) = listener {
                let _ = listener.join();
            }
            result
        })?;
        Ok(Self { messages, worker: Some(worker), failure })
    }

    /// What has gone wrong, if anything has.
    pub fn failure(&self) -> Option<Failure> {
        self.failure.lock().unwrap_or_else(PoisonError::into_inner).clone()
    }

    /// Fails if the encoder is not at work any more.
    pub fn add(&self, picture: IMFSample, is_key: bool) -> Outcome<()> {
        let message = Message::Picture(Shared::new(picture), is_key);
        let ended = || Failure::new("encode", "the encoder has stopped");
        self.messages.send(message).map_err(|_| self.failure().unwrap_or_else(ended))
    }

    /// Waits until everything is encoded.
    pub fn finish(mut self) -> Outcome<()> {
        let _ = self.messages.send(Message::End);
        self.join()
    }

    /// Gives up what is not encoded yet, and returns when the encoder is gone.
    pub fn stop(&mut self) {
        let _ = self.messages.send(Message::Stop);
        let _ = self.join();
    }

    fn join(&mut self) -> Outcome<()> {
        let Some(worker) = self.worker.take() else { return Ok(()) };
        worker.join().unwrap_or_else(|_| Err(Failure::new("encode", "the thread has come to a sudden end")))
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.stop();
    }
}

fn spawn<T: Send + 'static>(name: &str, work: impl FnOnce() -> T + Send + 'static) -> Outcome<JoinHandle<T>> {
    thread::Builder::new().name(name.into()).spawn(work).at("start a thread")
}

fn work(encoder: &Encoder, inbox: &Receiver<Message>, mut deliver: Deliver) -> Outcome<()> {
    let (_urgent, _waits) = (Urgent::begin(), ShortWaits::begin());
    encoder.start()?;
    if encoder.events().is_some() { answer(encoder, inbox, &mut deliver) } else { call(encoder, inbox, &mut deliver) }
}

fn unwanted() -> Failure {
    Failure::new("encode", "nobody wants it any more")
}

/// For an encoder that says what it wants.
fn answer(encoder: &Encoder, inbox: &Receiver<Message>, deliver: &mut Deliver) -> Outcome<()> {
    let mut waiting = VecDeque::new();
    let mut wanted = 0;
    let (mut is_over, mut is_ending) = (false, false);
    loop {
        match inbox.recv_timeout(PATIENCE) {
            Ok(Message::Picture(picture, is_key)) => waiting.push_back((picture, is_key)),
            Ok(Message::End) => is_over = true,
            Ok(Message::Stop) => return Err(unwanted()),
            Ok(Message::Wants) => wanted += 1,
            Ok(Message::Has) => {
                encoder.take(deliver)?;
            }
            Ok(Message::Empty) => return Ok(()),
            Ok(Message::Failed(failure)) => return Err(failure),
            // A screen on which nothing changes sends no pictures either.
            Err(RecvTimeoutError::Timeout) if waiting.is_empty() && !is_ending => {}
            Err(error) => return Err(Failure::new("wait for the encoder", error)),
        }
        while wanted > 0
            && let Some((picture, is_key)) = waiting.pop_front()
        {
            encoder.add(&picture, is_key)?;
            wanted -= 1;
        }
        if is_over && waiting.is_empty() && !is_ending {
            is_ending = true;
            encoder.end()?;
        }
    }
}

/// For an encoder that does its work while it is called.
fn call(encoder: &Encoder, inbox: &Receiver<Message>, deliver: &mut Deliver) -> Outcome<()> {
    loop {
        match inbox.recv() {
            Ok(Message::Picture(picture, is_key)) => encoder.add(&picture, is_key)?,
            Ok(Message::End) => break,
            _ => return Err(unwanted()),
        }
        while encoder.take(deliver)? {}
    }
    encoder.end()?;
    while encoder.take(deliver)? {}
    Ok(())
}

fn listen(events: &IMFMediaEventGenerator, messages: &Sender<Message>) {
    loop {
        let message = next(events).unwrap_or_else(Message::Failed);
        let is_last = matches!(message, Message::Empty | Message::Failed(_));
        if messages.send(message).is_err() || is_last {
            return;
        }
    }
}

fn next(events: &IMFMediaEventGenerator) -> Outcome<Message> {
    loop {
        // SAFETY: Waits for the encoder. When that is shut down, the call fails.
        let kind = unsafe {
            let event = events.GetEvent(MF_EVENT_FLAG_NONE).at("wait for the encoder")?;
            event.GetStatus().and_then(|status| status.ok()).at("encode")?;
            MF_EVENT_TYPE(event.GetType().at("wait for the encoder")? as i32)
        };
        if kind == METransformNeedInput {
            return Ok(Message::Wants);
        } else if kind == METransformHaveOutput {
            return Ok(Message::Has);
        } else if kind == METransformDrainComplete {
            return Ok(Message::Empty);
        }
    }
}
