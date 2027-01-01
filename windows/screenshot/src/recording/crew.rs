//! The program that makes the movie, the folder in which it does that, and what it has been told so far.

use screenshot_recording::{CameraLook, RecordJob, ToRecorder};
use screenshot_settings::Settings;

use super::plan::{self, Target};
use super::workshop::Workshop;
use crate::geometry::Area;
use crate::recorder::Client;

#[derive(Debug, Default)]
pub struct Crew {
    client: Option<Client>,
    /// Takes a moment to make, because it may be on a slow disk.
    pub workshop: Option<Workshop>,
    /// What it has got ready.
    job: Option<RecordJob>,
    /// The window that it shows.
    camera: Option<CameraLook>,
    has_begun: bool,
}

impl Crew {
    /// Nothing that somebody has told another program counts for this one.
    pub fn hire(&mut self, client: Client) {
        *self = Self { client: Some(client), workshop: self.workshop.take(), ..Self::default() };
    }

    /// There is no program any more.
    pub fn dismiss(&mut self) {
        *self = Self { workshop: self.workshop.take(), ..Self::default() };
    }

    /// Nobody wants anything of it any more. It finishes what it has begun, and its end is told. Returns false if there
    /// is none.
    pub fn let_go(&mut self) -> bool {
        let Some(client) = &mut self.client else { return false };
        client.let_go();
        true
    }

    pub fn is_there(&self) -> bool {
        self.client.is_some()
    }

    /// Whether news with this number come from it.
    pub fn is(&self, client: u32) -> bool {
        self.client.as_ref().is_some_and(|known| known.id == client)
    }

    pub fn say(&self, message: ToRecorder) {
        if let Some(client) = &self.client {
            client.say(message);
        }
    }

    /// Gets everything ready for a movie as the settings want it. It is not told the same thing twice.
    pub fn prepare(&mut self, settings: &Settings, target: &Target) {
        let Some(workshop) = self.workshop.as_ref().filter(|_| self.is_there() && !self.has_begun) else { return };
        let job = plan::job(settings, target, std::process::id(), workshop.folder.clone());
        if self.job.as_ref() != Some(&job) {
            self.say(ToRecorder::Prepare { job: job.clone() });
            self.job = Some(job);
        }
    }

    /// There is no movie any more that it has got ready or begun. The next one needs all of that again, and gets a
    /// folder of its own. The camera stays where it is.
    pub fn start_over(&mut self) {
        (self.job, self.has_begun) = (None, false);
    }

    /// Shows the camera as the settings want it, before the movie and while it is recorded. `stage` is where its window
    /// may be, on the desktop.
    pub fn show_camera(&mut self, settings: &Settings, stage: Area, scale: f32) {
        let look = plan::camera(settings, stage, scale);
        if self.is_there() && self.camera != look {
            self.say(ToRecorder::Camera { look: look.clone() });
            self.camera = look;
        }
    }

    /// The user has changed that window there.
    pub fn know_camera(&mut self, look: Option<CameraLook>) {
        self.camera = look;
    }

    /// The movie begins, with whatever it has got ready. Returns false if it cannot yet, or has been told already.
    pub fn begin(&mut self, settings: &Settings, target: &Target) -> bool {
        if self.has_begun || !self.is_there() || self.workshop.is_none() {
            return false;
        }
        self.prepare(settings, target);
        self.say(ToRecorder::Start);
        self.has_begun = true;
        true
    }
}
