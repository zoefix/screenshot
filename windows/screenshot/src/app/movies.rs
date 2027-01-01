//! What becomes of a finished movie: a file in the folder of the user, the clipboard, and a thumbnail that tells how
//! far it is until then.

use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};
use std::thread;

use screenshot_output::{self as output, Failure, Source, Style, Surroundings, Thumbnail};
use screenshot_recording::{MovieJob, Recorded, UNFINISHED};
use screenshot_settings::{OutputStyle, RecordFormat, Settings, key};
use windows::Win32::Foundation::HWND;
use windows::core::Result;

use super::{App, Sendable};
use crate::geometry::{Area, Size};
use crate::history::{Details, Kind, copy_files};
use crate::recorder::{self, Insight};
use crate::recording::{Workshop, bring, conversion, forgetting, left_behind, length, remembering};
use crate::report::now;
use crate::texts::{self, Text};
use crate::thumbnail::{Card, Clip, Kept, largest};

/// A movie in the folder where it was made, on its way to the user.
#[derive(Debug)]
pub struct Reel {
    pub workshop: Workshop,
    pub movie: Recorded,
    /// One of its pictures in small, if there is any.
    pub poster: Option<Thumbnail>,
    /// Where it was recorded: the number of the monitor, and the area on the desktop.
    pub monitor: usize,
    pub origin: Area,
    /// The program that it shows.
    pub source: Source,
    pub format: RecordFormat,
}

/// Everything that a thread needs to give a movie its place and its name.
#[derive(Debug, Clone)]
pub struct Archive {
    settings: Settings,
    surroundings: Surroundings,
}

/// What has become of a movie.
struct Delivered {
    file: io::Result<PathBuf>,
    /// The file is a movie, but not what the user wants.
    is_makeshift: bool,
}

impl Archive {
    /// The same as for images. If that one is not there at the moment, such as on a stick that somebody has pulled out,
    /// the usual one has to do.
    pub fn folder(&self, source: &Source) -> PathBuf {
        let order = output::destination(&self.settings, &self.surroundings, source, (1, 1)).ok();
        let folder = order.and_then(|order| order.path.parent().map(Path::to_owned));
        folder.unwrap_or_else(|| self.surroundings.save_folder.clone())
    }

    /// Makes what the user wants of a movie, and puts it where it belongs. `tell` hears how many percent are done.
    fn finish(&self, reel: &Reel, job: Option<MovieJob>, tell: impl Fn(u32)) -> Delivered {
        let (mut file, mut extension, mut is_makeshift) = (reel.workshop.movie(), "mp4", false);
        if let Some(job) = job {
            let (wanted, mut last) = (job.format.extension(), 0);
            let target = reel.workshop.converted(wanted);
            let made = recorder::convert(&file, &target, job, |share| {
                let percent = (share * 100.0) as u32;
                if percent > last {
                    last = percent;
                    tell(percent);
                }
            });
            match made {
                Ok(()) => (file, extension) = (target, wanted),
                // The movie itself is there, which is better than nothing.
                Err(_) => is_makeshift = true,
            }
        }
        let size = (reel.movie.width, reel.movie.height);
        let name = output::file_name(&self.settings, &self.surroundings, &reel.source, size);
        let file = bring(&file, &self.folder(&reel.source), &name, extension);
        if file.is_ok() {
            reel.workshop.close();
        }
        Delivered { file, is_makeshift }
    }
}

pub fn unsaved(error: &io::Error) -> Failure {
    let text = match error.kind() {
        ErrorKind::PermissionDenied => "error.save.permission",
        ErrorKind::StorageFull => "error.save.space",
        _ => "error.save.other",
    };
    Failure { text, detail: error.kind().to_string() }
}

/// What is known of a movie that nobody can make whole. Most players show it all the same, up to the place where it
/// ends.
fn as_it_is(workshop: &Workshop) -> Option<Recorded> {
    workshop.has_pictures().then(|| Recorded {
        file: UNFINISHED.to_owned(),
        seconds: 0.0,
        bytes: workshop.size(),
        width: 0,
        height: 0,
        sounds: Vec::new(),
        lost: 0,
    })
}

/// A picture for a card. Movies have nothing that shines through, whatever the last byte of a pixel says.
pub fn poster((width, height): (u32, u32), mut pixels: Vec<u8>) -> Option<Thumbnail> {
    let is_complete = width > 0 && height > 0 && pixels.len() == width as usize * height as usize * 4;
    pixels.chunks_exact_mut(4).for_each(|pixel| pixel[3] = u8::MAX);
    is_complete.then_some(Thumbnail { width, height, pixels })
}

impl App {
    pub(super) fn archive(&self) -> Archive {
        let surroundings =
            Surroundings { file_name: texts::RECORDING_NAME.get().to_owned(), ..self.home.surroundings() };
        Archive { settings: self.settings.clone(), surroundings }
    }

    /// From now on there is something in this folder that must not get lost, even if the computer comes to a sudden
    /// end.
    pub(super) fn remember_workshop(&mut self, folder: &Path) {
        let list = self.settings.get(&key::UNFINISHED_RECORDING);
        self.settings.set(&key::UNFINISHED_RECORDING, remembering(&list, folder));
        self.save_settings();
    }

    pub(super) fn forget_workshop(&mut self, folder: &Path) {
        let list = self.settings.get(&key::UNFINISHED_RECORDING);
        let rest = forgetting(&list, folder);
        if rest != list {
            self.settings.set(&key::UNFINISHED_RECORDING, rest);
            self.save_settings();
        }
    }

    /// Nobody wants what is in it.
    pub(super) fn clear_away(&mut self, workshop: Workshop) {
        self.forget_workshop(&workshop.folder);
        // A program that hangs is ended after a while, and holds on to its files until then.
        thread::spawn(move || (0..6).any(|_| workshop.close()));
    }

    // MARK: On the way

    pub(super) fn deliver_movie(&mut self, mut reel: Reel) -> Result<()> {
        let job = conversion(reel.format, &reel.movie);
        let card = self.show_movie(&mut reel)?.map(Sendable);
        let (archive, mail) = (self.archive(), self.mail.0.clone());
        thread::spawn(move || {
            let window = card.map(Sendable::get);
            let delivered = archive.finish(&reel, job, |percent| {
                let window = window.map(Sendable);
                mail.run(move |app| match window.map(Sendable::get) {
                    Some(window) => app.thumbnails.show_progress(&app.easel, window, percent),
                    None => Ok(()),
                });
            });
            let (window, workshop, monitor) = (window.map(Sendable), reel.workshop, reel.monitor);
            mail.run(move |app| app.take_movie(window.map(Sendable::get), workshop, delivered, monitor));
        });
        Ok(())
    }

    /// The card is there at once, and tells how far the movie is. Returns its window, unless there is none.
    fn show_movie(&mut self, reel: &mut Reel) -> Result<Option<HWND>> {
        let monitors = self.monitors();
        let Some(monitor) = monitors.get(reel.monitor).filter(|_| self.settings.get(&key::SHOW_THUMBNAIL)) else {
            return Ok(None);
        };
        let Some(picture) = reel.poster.take() else { return Ok(None) };
        let style = Style::new(&self.settings, &self.home.surroundings(), Some(OutputStyle::Plain));
        let size = Size { width: reel.movie.width as i32, height: reel.movie.height as i32 };
        let card = Card {
            picture,
            kept: Kept::movie(None, style, Details::new(Kind::Selection, reel.source.clone())),
            monitor: reel.monitor,
            scale: monitor.scale,
            clip: Some(Clip { length: length(reel.movie.seconds), size, percent: Some(0) }),
            is_secret: self.settings.get(&key::EXCLUDE_OWN_WINDOWS),
            is_calm: self.is_calm,
        };
        self.thumbnails.add(&self.easel, card, reel.origin, &monitors)?;
        Ok(self.thumbnails.newest())
    }

    fn take_movie(
        &mut self,
        window: Option<HWND>,
        workshop: Workshop,
        Delivered { file, is_makeshift }: Delivered,
        monitor: usize,
    ) -> Result<()> {
        let file = match file {
            Ok(file) => file,
            Err(error) => {
                // It is still in its folder, and the next start tries again.
                if let Some(window) = window {
                    self.close_thumbnail(window)?;
                }
                return self.explain(&unsaved(&error), monitor);
            }
        };
        self.clear_away(workshop);
        if self.settings.get(&key::COPY_RECORDING) {
            self.copy_movie(file.clone())?;
        }
        let is_shown = match window {
            Some(window) => self.thumbnails.complete(&self.easel, window, &file)?,
            None => false,
        };
        self.report.note("movie", &file.display().to_string());
        if let Some(panel) = window.and_then(|window| self.thumbnails.panel(window)) {
            if !is_makeshift {
                panel.announce(texts::RECORD_SAVED.get());
            }
            let Area { left, top, right, bottom } = panel.place;
            self.report.say("card", &[left.into(), top.into(), right.into(), bottom.into()]);
        }
        if is_makeshift {
            self.tell(texts::ERROR_RECORD_FINISH.get(), monitor)
        } else if !is_shown && self.notice.is_none() {
            self.tell(texts::RECORD_SAVED.get(), monitor)
        } else {
            Ok(())
        }
    }

    /// The file itself goes to the clipboard, so that it can be pasted into a chat.
    pub(super) fn copy_movie(&mut self, file: PathBuf) -> Result<()> {
        // An image that still waits for the clipboard is older than this.
        self.parcel = None;
        let files = [file];
        self.copy_patiently(Box::new(move |window| copy_files(window, &files)), 0)?;
        self.report.say("movie-copied", &[now()]);
        Ok(())
    }

    // MARK: After a sudden end

    /// Makes whole what there is of a movie, and delivers it. `words` say what has happened, if there is anything left.
    pub(super) fn rescue(&mut self, workshop: Workshop, monitor: usize, origin: Area, words: Text) {
        let (format, mail) = (self.settings.get(&key::RECORD_FORMAT), self.mail.0.clone());
        let scale = self.monitors().get(monitor).map_or(1.0, |monitor| monitor.scale);
        thread::spawn(move || {
            // If this program has come back quickly, the other one may still be writing, and two at a time would ruin the
            // movie. Should that never end, the next start has another look.
            if !workshop.wait() {
                return;
            }
            let repaired = recorder::repair(&workshop.movie());
            let (movie, format) = match repaired {
                Ok(movie) => (Some(movie).filter(|movie| movie.seconds > 0.0), format),
                Err(_) => (as_it_is(&workshop), RecordFormat::Mp4),
            };
            let (width, height) = largest(scale);
            let look = || recorder::look_into(&workshop.movie(), (1, width, height)).ok();
            let insight = movie.as_ref().filter(|movie| movie.seconds > 0.0).and_then(|_| look());
            let poster =
                insight.and_then(|Insight { strip: (_, width, height), pixels, .. }| poster((width, height), pixels));
            mail.run(move |app| {
                let Some(movie) = movie else {
                    app.clear_away(workshop);
                    return app.tell(texts::REPLAY_FAILED.get(), monitor);
                };
                let source = Source::default();
                app.deliver_movie(Reel { workshop, movie, poster, monitor, origin, source, format })?;
                app.tell(words.get(), monitor)
            });
        });
    }

    /// The last time, the program or the computer has come to a sudden end while there was something in these folders.
    pub(super) fn rescue_left_behind(&mut self) {
        let origin = self.monitors().first().map(|monitor| monitor.place).unwrap_or_default();
        for workshop in left_behind(&self.settings.get(&key::UNFINISHED_RECORDING)) {
            if workshop.has_pictures() {
                self.rescue(workshop, 0, origin, texts::RECORD_RESCUED);
            } else {
                self.clear_away(workshop);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_poster_has_as_many_pixels_as_it_says() {
        assert_eq!(poster((2, 1), vec![1, 2, 3, 0, 5, 6, 7, 9]).unwrap().pixels, [1, 2, 3, 255, 5, 6, 7, 255]);
        assert!(poster((2, 2), vec![0; 8]).is_none());
        assert!(poster((0, 0), Vec::new()).is_none());
    }
}
