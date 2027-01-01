//! Writes movies.

use std::fs::File;
use std::io;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use screenshot_recording::Codec;
use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;

use crate::disk::{Disk, Shelf};
use crate::engine::{Engine, can_encode};
use crate::failure::{At, Failure, Outcome};
use crate::film::{Film, Gatherer, Piece, Rhythm, Track};
use crate::fitting::Area;
use crate::graphics::Graphics;
use crate::plan::{Moment, Plan, SECONDS_BETWEEN_KEYS, SOUND_BITS, Written};
use crate::sound::{LEAD, Voice};

impl Shelf for Film<File> {
    fn put(&mut self, piece: Piece) -> io::Result<()> {
        self.add(&piece)
    }

    fn bytes(&self) -> u64 {
        Film::bytes(self)
    }
}

/// Writes pictures and sounds into a movie while they come in. Whatever happens, all but the last second can be rescued
/// with `repair`. Times are those of the movie, and 0 is its beginning.
#[derive(Debug)]
pub struct MovieWriter {
    engine: Engine,
    voices: Vec<Voice>,
    gatherer: Arc<Mutex<Gatherer>>,
    disk: Disk<Film<File>>,
}

pub fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl MovieWriter {
    pub fn create(file: &Path, plan: &Plan, graphics: &Graphics) -> Outcome<Self> {
        Self::create_named(file, plan, graphics, &[])
    }

    /// The names are for the sounds, in their order. Those that list the tracks of a movie show them, and so does
    /// `rescue`.
    pub fn create_named(file: &Path, plan: &Plan, graphics: &Graphics, names: &[&str]) -> Outcome<Self> {
        plan.check()?;
        let engine = Engine::start(plan, graphics, SECONDS_BETWEEN_KEYS)?;
        let voices = (0..plan.sounds).map(|_| Voice::open(SOUND_BITS)).collect::<Outcome<Vec<_>>>()?;
        let tracks = tracks(engine.size(), &voices, names);
        let disk = Disk::start(Film::new(File::create(file).at("create the movie")?, tracks))?;
        let gatherer = Gatherer::new(Rhythm::Seconds, Some(engine.stream()), voices.len(), LEAD);
        let gatherer = Arc::new(Mutex::new(gatherer));
        let (target, entrance) = (gatherer.clone(), disk.entrance().clone());
        engine.connect(move |picture, time| {
            let piece = lock(&target).add_picture(picture, time)?;
            piece.map_or(Ok(()), |piece| entrance.put(piece))
        });
        Ok(Self { engine, voices, gatherer, disk })
    }

    /// May be smaller than planned, if no encoder can do more.
    pub fn size(&self) -> (u32, u32) {
        self.engine.size()
    }

    /// Whether all of the work is done by the processor.
    pub fn is_slow(&self) -> bool {
        self.engine.is_slow()
    }

    /// A picture in BGRA, later than all before. It stays until the next one. Returns false if it is lost, because
    /// there was no room for it and nobody wanted to wait.
    pub fn add_picture(&mut self, picture: &ID3D11Texture2D, time: i64, waits: bool) -> Outcome<bool> {
        self.add_part(picture, Area::whole((u32::MAX, u32::MAX)), time, waits)
    }

    /// Only a part of a picture. If that has another size than the pictures of the plan, it gets as large as it fits,
    /// with black around it.
    pub fn add_part(&mut self, picture: &ID3D11Texture2D, part: Area, time: i64, waits: bool) -> Outcome<bool> {
        self.engine.add(picture, part, time, waits, false)
    }

    /// Sound that belongs right behind what came before. If it does not, silence fills the gap, or what is too late is
    /// left out.
    pub fn add_sound(&mut self, track: usize, sound: &[Moment], time: i64) -> Outcome<()> {
        let voice =
            self.voices.get_mut(track).ok_or_else(|| Failure::new("write a sound", "there is no such track"))?;
        let gatherer = &self.gatherer;
        voice.add(sound, time, &mut |data| {
            lock(gatherer).add_sound(track, data);
        })
    }

    /// How large the movie is by now.
    pub fn bytes(&self) -> u64 {
        self.disk.entrance().bytes() + lock(&self.gatherer).size()
    }

    /// The last picture stays until `end`. If this fails, there may still be a movie up to where something went wrong,
    /// which `repair` finds.
    pub fn finish(self, end: i64) -> Outcome<Written> {
        let Self { engine, mut voices, gatherer, disk } = self;
        let mut result = engine.finish();
        for (track, voice) in voices.iter_mut().enumerate() {
            let heard = voice.finish(end, &mut |data| {
                lock(&gatherer).add_sound(track, data);
            });
            result = result.and(heard);
        }
        if let Some(piece) = lock(&gatherer).finish(end) {
            // Whatever goes wrong there is known below.
            let _ = disk.entrance().put(piece);
        }
        let (mut film, failure) = disk.close()?;
        let written = film.finish(None).at("finish the movie");
        result.and(failure.map_or(Ok(()), Err)).and(written)
    }
}

/// The pictures first, and then all sounds.
pub fn tracks(size: (u32, u32), voices: &[Voice], names: &[&str]) -> Vec<Track> {
    let names = names.iter().copied().chain(std::iter::repeat(""));
    let sounds = voices.iter().zip(names).map(|(voice, name)| Track { name: name.to_owned(), ..voice.track() });
    std::iter::once(Track::pictures(size)).chain(sounds).collect()
}

/// Whether this computer can write such a movie as it is, without making it smaller. An encoder has really delivered a
/// picture then.
pub fn can_write(codec: Codec, size: (u32, u32), rate: u32, graphics: &Graphics) -> bool {
    can_encode(codec, size, rate, graphics)
}
