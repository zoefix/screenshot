//! Keeps the last seconds of a display.

use std::fs::File;
use std::path::Path;
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;

use crate::disk::{Disk, Entrance};
use crate::engine::Engine;
use crate::failure::{At, Failure, Outcome};
use crate::film::{Gatherer, Rhythm, Track, units};
use crate::fitting::Area;
use crate::graphics::Graphics;
use crate::movie_writer::{lock, tracks};
use crate::plan::{Moment, Plan, SOUND_BITS, Written};
use crate::ring::{Ring, assemble};
use crate::sound::{LEAD, Voice};

/// How long the last moment may take until it is on the disk.
const PATIENCE: Duration = Duration::from_secs(4);
const PAUSE: Duration = Duration::from_millis(30);

/// Keeps the last seconds on the disk, in pieces of a second. Each of them can be the beginning of a movie. Times count
/// from the first picture.
#[derive(Debug)]
pub struct Keeper {
    engine: Engine,
    voices: Vec<Voice>,
    gatherer: Arc<Mutex<Gatherer>>,
    disk: Disk<Ring>,
    tracks: Vec<Track>,
}

impl Keeper {
    /// The pieces go into `folder`, and what another process has left there is deleted. The names are for the sounds.
    pub fn create(folder: &Path, plan: &Plan, seconds: u32, graphics: &Graphics, names: &[&str]) -> Outcome<Self> {
        plan.check()?;
        let ring = Ring::new(folder, seconds).at("keep the last seconds")?;
        let engine = Engine::start(plan, graphics, 1)?;
        let voices = (0..plan.sounds).map(|_| Voice::open(SOUND_BITS)).collect::<Outcome<Vec<_>>>()?;
        let tracks = tracks(engine.size(), &voices, names);
        let disk = Disk::start(ring)?;
        let gatherer = Gatherer::new(Rhythm::Keys, Some(engine.stream()), voices.len(), LEAD);
        let gatherer = Arc::new(Mutex::new(gatherer));
        let (target, entrance) = (gatherer.clone(), disk.entrance().clone());
        engine.connect(move |picture, time| {
            let piece = lock(&target).add_picture(picture, time)?;
            piece.map_or(Ok(()), |piece| entrance.put(piece))
        });
        Ok(Self { engine, voices, gatherer, disk, tracks })
    }

    /// May be smaller than planned, if no encoder can do more.
    pub fn size(&self) -> (u32, u32) {
        self.engine.size()
    }

    /// Whether all of the work is done by the processor.
    pub fn is_slow(&self) -> bool {
        self.engine.is_slow()
    }

    /// The same as for a movie. A screen that does not change needs a picture every few seconds: a piece lasts until
    /// the next one.
    pub fn add_part(&mut self, picture: &ID3D11Texture2D, part: Area, time: i64, waits: bool) -> Outcome<bool> {
        self.engine.add(picture, part, time, waits, false)
    }

    /// The same as for a movie.
    pub fn add_sound(&mut self, track: usize, sound: &[Moment], time: i64) -> Outcome<()> {
        let voice = self.voices.get_mut(track).ok_or_else(|| Failure::new("keep a sound", "there is no such track"))?;
        let gatherer = &self.gatherer;
        voice.add(sound, time, &mut |data| {
            lock(gatherer).add_sound(track, data);
        })
    }

    /// Everything until now can become a movie. That ends with this picture, and the replay goes on with it.
    pub fn cut(&mut self, picture: &ID3D11Texture2D, part: Area, time: i64) -> Outcome<Clip> {
        self.engine.add(picture, part, time, true, true)?;
        Ok(Clip { entrance: self.disk.entrance().clone(), end: units(time), tracks: self.tracks.clone() })
    }

    /// Deletes everything that was kept. There must not be any clip any more.
    pub fn close(self) {
        let Self { engine, disk, .. } = self;
        drop(engine);
        drop(disk.close());
    }
}

/// The last seconds before a certain moment. Meanwhile the replay goes on, so this is for another thread.
#[derive(Debug)]
pub struct Clip {
    entrance: Entrance<Ring>,
    /// In units of a movie.
    end: u64,
    tracks: Vec<Track>,
}

impl Clip {
    /// Makes a movie of them without encoding anything again.
    pub fn save(self, file: &Path) -> Outcome<Written> {
        let step = "save the last seconds";
        let start = Instant::now();
        let mut kept = loop {
            let (sender, answer) = mpsc::channel();
            self.entrance.ask(move |ring: &mut Ring| {
                // Somebody waits for it just below.
                let _ = sender.send(ring.kept());
            })?;
            let kept = answer.recv().at(step)?;
            if kept.last().is_some_and(|last| last.end() >= self.end) || start.elapsed() > PATIENCE {
                break kept;
            }
            thread::sleep(PAUSE);
        };
        kept.retain(|piece| piece.begin() < self.end);
        let medium = File::options().read(true).write(true).create(true).truncate(true).open(file).at(step)?;
        assemble(&kept, &self.tracks, medium).at(step)
    }
}
