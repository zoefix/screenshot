//! From an area to a long image of what scrolls through it.

use std::thread;

use screenshot_output::{self as output, Failure, LongImage, Shot, Source, Style, Surroundings, Thumbnail};
use screenshot_settings::{Settings, key};
use windows::Win32::UI::WindowsAndMessaging::MSG;
use windows::core::Result;

use super::{App, CHANGED, Sendable};
use crate::geometry::Area;
use crate::history::{Capture, Details, Keeper, Kind};
use crate::monitors;
use crate::output::Parcel;
use crate::report::now;
use crate::resident::accent;
use crate::scrolling::{Inbox, News, Roll, Start, Wish, Work};
use crate::source;
use crate::texts;
use crate::thumbnail::{Card, Kept, largest};

/// Less than this, in pixels, and there is nothing that two pictures could have in common.
const SMALLEST: i32 = 40;
/// How large the image in the history is at most, in pixels.
const PREVIEW: (u32, u32) = (640, 640);

/// Everything that a thread needs to finish the image.
struct Finishing {
    settings: Settings,
    surroundings: Surroundings,
    source: Source,
    keeper: Keeper,
    /// Pixels per point.
    scale: f32,
}

/// What comes of it in the end.
struct Done {
    parcel: Parcel,
    kept: Kept,
    card: Thumbnail,
}

impl Finishing {
    /// The encoder writes everything into the files of `kept`, and only what the clipboard needs is ever in memory.
    /// Returns nothing if nobody waits for it any more.
    fn run(
        &self,
        long: LongImage,
        style: Style,
        mut kept: Kept,
        inbox: &Inbox,
    ) -> std::result::Result<Option<Done>, Failure> {
        let finished = long.finish(&style, largest(self.scale), PREVIEW)?;
        if inbox.is_over() {
            kept.discard();
            return Ok(None);
        }
        let (width, height) = finished.original_size;
        let name = output::file_name(&self.settings, &self.surroundings, &self.source, (width, height));
        kept.complete(&name, style, &finished).map_err(|error| interrupted(&error))?;
        let parcel = kept.parcel()?;
        // Nobody has all of its pixels, so this tells only how many there are.
        let shot = Shot { pixels: Vec::new(), width, height, scale: self.scale.into(), is_shaped: false };
        let programs: Vec<String> = self.source.program.iter().cloned().collect();
        let capture = Capture {
            kind: Kind::Long,
            shot: &shot,
            marks: None,
            style: self.settings.get(&key::STYLE),
            source: &self.source,
            programs: Some(&programs),
            preview: &finished.preview,
        };
        kept.capture = self.keeper.keep_png(&finished.original, &capture, &self.settings);
        Ok(Some(Done { parcel, kept, card: finished.card }))
    }
}

fn interrupted(error: &std::io::Error) -> Failure {
    Failure { text: "error.scroll", detail: error.kind().to_string() }
}

impl App {
    /// The selection is over, and everything on the screen moves again. `area` is in the pixels of the monitor.
    pub(super) fn begin_scrolling(&mut self, monitor: usize, area: Area) -> Result<()> {
        self.stop_scrolling();
        let index = monitor;
        let Some(monitor) = self.monitors().get(index).cloned() else { return Ok(()) };
        let Some(area) = area.shared_with(monitor.bounds()) else { return Ok(()) };
        if area.width().min(area.height()) < SMALLEST {
            return self.tell(texts::ERROR_SCROLL.get(), index);
        }
        let area = area.moved(monitor.place.left, monitor.place.top);
        let is_secret = self.settings.get(&key::EXCLUDE_OWN_WINDOWS);
        let start = Start { monitor, index, area, accent: accent(), is_secret, is_calm: self.is_calm };
        self.roll = Some(Roll::new(&self.easel, start)?);
        self.capture_roll();
        if let Some(roll) = &self.roll {
            let Area { left, top, right, bottom } = roll.play_button();
            self.report.say("rolling", &[left.into(), top.into(), right.into(), bottom.into()]);
        }
        Ok(())
    }

    /// Starts the thread that hands the pictures to the encoder, and finishes the image when somebody wants it.
    fn capture_roll(&mut self) {
        let Some(roll) = &self.roll else { return };
        let (id, inbox, place) = (roll.id, roll.inbox.clone(), roll.monitor().place);
        let area = roll.area.moved(-place.left, -place.top);
        let gpu = self.easel.gpu.clone();
        let work = Work { gpu, area, place: roll.area, frames: roll.frames(), preview: roll.preview() };
        let monitor = self.uses_sessions.then(|| Sendable(roll.monitor().handle));
        let finishing = Finishing {
            settings: self.settings.clone(),
            surroundings: self.home.surroundings(),
            source: page_in(roll.area),
            keeper: self.keeper.clone(),
            scale: roll.monitor().scale,
        };
        let (thumbnails, mail) = (self.home.thumbnails.clone(), self.mail.0.clone());
        thread::spawn(move || {
            let tell = |news: News| mail.run(move |app| app.hear_roll(id, news));
            let style = Style::new(&finishing.settings, &finishing.surroundings, None);
            let programs = finishing.source.program.clone().map(|program| vec![program]);
            let details = Details { programs, ..Details::new(Kind::Long, finishing.source.clone()) };
            let kept = match Kept::empty(&thumbnails, style, details) {
                Ok(kept) => kept,
                Err(error) => return tell(News::Over(interrupted(&error))),
            };
            let wanted = work.run(monitor.map(Sendable::get), kept.folder(), &inbox, tell);
            let Some((long, style)) = wanted else { return kept.discard() };
            let done = finishing.run(long, style, kept.clone(), &inbox).inspect_err(|_| kept.discard());
            if let Some(done) = done.transpose() {
                mail.run(move |app| app.take_long_image(id, done));
            }
        });
    }

    fn hear_roll(&mut self, id: u32, news: News) -> Result<()> {
        // Somebody selects something else meanwhile, and a frozen picture is no page.
        if self.visit.is_some() {
            self.stop_scrolling();
        }
        let Some(roll) = self.roll.as_mut().filter(|roll| roll.id == id) else { return Ok(()) };
        match news {
            News::Looking(time) => {
                roll.look(time);
                Ok(())
            }
            News::Seen(progress, time, image) => {
                self.report.say("rolled", &[progress.length.into(), progress.position.into()]);
                roll.saw(&self.easel, progress, time, image.as_ref())
            }
            // As much as there is, is better than nothing.
            News::Over(failure) if roll.has_image() => {
                self.report.note("failure", &failure.to_string());
                self.finish_scrolling()
            }
            News::Over(failure) => {
                let index = roll.index;
                self.stop_scrolling();
                self.explain(&failure, index)
            }
        }
    }

    pub(super) fn roll_input(&mut self, message: &MSG) -> Result<()> {
        let Some(roll) = &mut self.roll else { return Ok(()) };
        if message.message == CHANGED {
            // The system says this all the time, mostly for reasons that have nothing to do with the monitors.
            return if roll.is_in_place() { Ok(()) } else { self.finish_scrolling() };
        }
        match roll.input(&self.easel, message)? {
            Some(Wish::Finish) => self.finish_scrolling(),
            Some(Wish::Cancel) => {
                self.stop_scrolling();
                Ok(())
            }
            Some(Wish::Turn) => {
                roll.begin_again(&self.easel)?;
                self.capture_roll();
                Ok(())
            }
            None => Ok(()),
        }
    }

    /// Without a single picture there is nothing to finish.
    fn finish_scrolling(&mut self) -> Result<()> {
        let style = Style::new(&self.settings, &self.home.surroundings(), None);
        match &mut self.roll {
            Some(roll) if roll.is_finishing() => Ok(()),
            Some(roll) if roll.has_image() => {
                self.report.say("rolling-up", &[now()]);
                roll.finish(&self.easel, style)
            }
            _ => {
                self.stop_scrolling();
                Ok(())
            }
        }
    }

    /// Nothing is left of it, neither on the screen nor in a file.
    pub(super) fn stop_scrolling(&mut self) {
        if self.roll.take().is_some() {
            self.report.say("rolled-away", &[now()]);
            self.rest_soon();
        }
    }

    fn take_long_image(&mut self, id: u32, done: std::result::Result<Done, Failure>) -> Result<()> {
        let Some(roll) = self.roll.as_ref().filter(|roll| roll.id == id) else {
            // Somebody has changed their mind at the last moment.
            if let Ok(done) = done {
                self.forget_long_image(&done.kept);
            }
            return Ok(());
        };
        let (index, origin) = (roll.index, roll.area);
        self.stop_scrolling();
        let Done { parcel, kept, card } = match done {
            Ok(done) => done,
            Err(failure) => return self.explain(&failure, index),
        };
        self.parcel = Some((parcel, 0));
        self.put_on_clipboard()?;
        let monitors = self.monitors();
        let monitor = monitors.get(index).filter(|_| self.settings.get(&key::SHOW_THUMBNAIL));
        let Some(monitor) = monitor else {
            self.forget_long_image(&kept);
            return self.tell(texts::COPIED.get(), index);
        };
        let image = kept.image.display().to_string();
        let card = Card {
            picture: card,
            kept,
            monitor: index,
            scale: monitor.scale,
            clip: None,
            is_secret: self.settings.get(&key::EXCLUDE_OWN_WINDOWS),
            is_calm: self.is_calm,
        };
        self.thumbnails.add(&self.easel, card, origin, &monitors)?;
        self.thumbnails.announce(texts::COPIED.get());
        self.report.note("kept", &image);
        if let Some(panel) = self.thumbnails.newest().and_then(|window| self.thumbnails.panel(window)) {
            let Area { left, top, right, bottom } = panel.place;
            self.report.say("card", &[left.into(), top.into(), right.into(), bottom.into()]);
        }
        Ok(())
    }

    /// There is no thumbnail that its files could be for.
    fn forget_long_image(&self, kept: &Kept) {
        if let Some(capture) = &kept.capture {
            self.keeper.forget(capture);
        }
        kept.discard();
    }
}

/// The program whose window has the middle of an area of the desktop.
pub(super) fn page_in(area: Area) -> Source {
    let middle = area.origin().moved(area.width() / 2, area.height() / 2);
    let window = monitors::windows().into_iter().find(|window| window.place.contains(middle));
    window.map(|window| source::of(window.handle)).unwrap_or_default()
}
