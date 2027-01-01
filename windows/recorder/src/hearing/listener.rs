//! Listens on a thread of its own, whatever becomes of the devices meanwhile.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::thread;
use std::time::{Duration, Instant};

use screenshot_media::clock::MILLISECOND;
use screenshot_media::{At, Moment, Outcome, Urgent};
use windows::Win32::Foundation::E_ACCESSDENIED;
use windows::core::Result;

use super::client::Client;
use crate::bell::Bell;

/// So many packets may wait, of which each has about a hundredth of a second. What is lost becomes silence.
const MOST_WAITING: usize = 300;
/// How long to wait for a sound before looking whether anybody still needs it, in milliseconds.
const PATIENCE: u32 = 100;
/// How often to look whether the system uses another device.
const LOOK: Duration = Duration::from_secs(1);
/// Before the next try, if there is no device or nobody may use it.
const PAUSE: Duration = Duration::from_millis(1500);
/// The same if it has worked until now.
const MOMENT: Duration = Duration::from_millis(50);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ear {
    /// Everything that is played, except by this process and those that it has started.
    Computer { silent_process: u32 },
    /// The one with this identifier, or the one that the system uses if that is empty.
    Microphone { id: String },
}

impl Ear {
    /// How exact the times of its sounds are, on the clock. Some drivers of microphones only guess.
    pub fn tolerance(&self) -> i64 {
        match self {
            Self::Computer { .. } => 5 * MILLISECOND,
            Self::Microphone { .. } => 15 * MILLISECOND,
        }
    }
}

#[derive(Debug)]
pub enum Heard {
    /// A sound, and when it began.
    Sound(Vec<Moment>, i64),
    /// There is nothing to hear for the moment: nobody may use the device, or it does not work. Comes only once.
    Denied { is_forbidden: bool },
}

#[derive(Debug)]
pub struct Listener {
    inbox: Receiver<Heard>,
    is_over: Arc<AtomicBool>,
}

impl Listener {
    /// Rings whenever there is something to hear.
    pub fn start(ear: Ear, bell: &Arc<Bell>) -> Outcome<Self> {
        let (outbox, inbox) = mpsc::sync_channel(MOST_WAITING);
        let is_over = Arc::new(AtomicBool::new(false));
        let worker = Worker { ear, outbox, bell: bell.clone(), is_over: is_over.clone() };
        thread::Builder::new().name("listener".into()).spawn(move || worker.run()).at("start a thread")?;
        Ok(Self { inbox, is_over })
    }

    /// None if there is nothing new at the moment.
    pub fn next(&self) -> Option<Heard> {
        self.inbox.try_recv().ok()
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        // The thread hears about it within a moment, and nobody has to wait for that.
        self.is_over.store(true, Ordering::Relaxed);
    }
}

struct Worker {
    ear: Ear,
    outbox: SyncSender<Heard>,
    bell: Arc<Bell>,
    is_over: Arc<AtomicBool>,
}

impl Worker {
    fn run(self) {
        let _urgent = Urgent::begin();
        let mut was_denied = false;
        while !self.is_over() {
            // The system may ask the user meanwhile, which takes as long as it takes.
            match Client::open(&self.ear) {
                // Comes back when the device is gone, or when the system uses another one.
                Ok(mut client) => {
                    if self.follow(&mut client).is_err() {
                        thread::sleep(MOMENT);
                    }
                }
                Err(error) => {
                    if !was_denied {
                        was_denied = true;
                        self.say(Heard::Denied { is_forbidden: error.code() == E_ACCESSDENIED });
                    }
                    self.rest();
                }
            }
        }
    }

    fn is_over(&self) -> bool {
        self.is_over.load(Ordering::Relaxed)
    }

    fn say(&self, heard: Heard) {
        // Whoever is so late that there is no room any more gets silence.
        let _ = self.outbox.try_send(heard);
        self.bell.ring();
    }

    fn rest(&self) {
        let start = Instant::now();
        while start.elapsed() < PAUSE && !self.is_over() {
            thread::sleep(MOMENT);
        }
    }

    fn follow(&self, client: &mut Client) -> Result<()> {
        let mut looked = Instant::now();
        while !self.is_over() {
            client.read(PATIENCE, &mut |sound, time| self.say(Heard::Sound(sound.to_vec(), time)))?;
            if looked.elapsed() > LOOK {
                looked = Instant::now();
                if client.has_changed() {
                    break;
                }
            }
        }
        Ok(())
    }
}
