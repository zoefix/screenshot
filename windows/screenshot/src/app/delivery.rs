//! What becomes of a selection: the clipboard, a file, a thumbnail, and what the user is told about them.

use std::thread;

use screenshot_codec::{PngOptions, encode_png};
use screenshot_model::MarkDocument;
use screenshot_output::{self as output, Failure, Finished, Order, Shot, Source, Style, Surroundings, Thumbnail};
use screenshot_painter::{Easel as Painter, Picture};
use screenshot_settings::{OutputStyle, Settings, StudioWindow, key};
use windows::Win32::Foundation::{E_FAIL, HWND};
use windows::Win32::UI::WindowsAndMessaging::SetTimer;
use windows::core::{Error, Result};

use super::arrivals::{Arrival, Image, Mailbox};
use super::pinning::{Keep, Pinned};
use super::{AGAIN, AGAIN_TIMER, App, MOST_TRIES, NOTICE_TIMER, Sendable};
use crate::access::patience;
use crate::freeze::{Gpu, photograph_window};
use crate::geometry::Area;
use crate::history::{Capture, Details, Keeper, Kind};
use crate::keyboard;
use crate::monitors::Monitor;
use crate::notice::{Notice, Offer, Page, reading_time};
use crate::output::Parcel;
use crate::report::now;
use crate::source;
use crate::texts::{self, Text};
use crate::thumbnail::{Action, Card, Kept, largest, open, recycle, reveal, shareable};
use crate::translation::{Content, Spot};

/// How large the image in the history is at most, in pixels.
const PREVIEW: (u32, u32) = (640, 640);
/// How much longer a notice stays that has a button, in milliseconds.
const TO_BUTTON: u32 = 5000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wish {
    Copy,
    Save,
    /// It stays in front of everything.
    Pin,
    /// What is written in it.
    Read,
    /// In another language, right where it is.
    Translate,
    Edit,
    /// A long image of what scrolls through the area.
    Roll,
    /// A movie of what happens there.
    Record,
}

/// What was selected.
#[derive(Debug)]
pub struct Captured {
    pub shot: Shot,
    /// In points, from the top left corner of the shot.
    pub marks: Option<MarkDocument>,
    /// One that was selected as a whole.
    pub window: Option<HWND>,
    pub kind: Kind,
    /// The look that the user has picked for this one.
    pub style: Option<OutputStyle>,
}

/// An image on its way.
#[derive(Debug, Clone)]
pub struct Delivery {
    pub wish: Wish,
    pub monitor: usize,
    /// Where it was on the desktop.
    pub origin: Area,
    /// The thumbnail that has asked for it, instead of a selection.
    pub thumbnail: Option<HWND>,
    /// The number of the translation that it is from. That goes as soon as the image is somewhere else.
    pub translation: Option<u32>,
}

impl Delivery {
    /// Of something that was selected.
    pub fn new(wish: Wish, monitor: usize, origin: Area) -> Self {
        Self { wish, monitor, origin, thumbnail: None, translation: None }
    }
}
// SAFETY: A window is a number that any thread may use.
unsafe impl Send for Delivery {}

/// Everything a thread needs to finish an image.
struct Work {
    delivery: Delivery,
    shot: Shot,
    /// To be captured by itself, without what lies over it.
    window: Option<Sendable<HWND>>,
    gpu: Gpu,
    scale: f32,
    settings: Settings,
    surroundings: Surroundings,
    look: OutputStyle,
    style: Style,
    thumbnails: std::path::PathBuf,
    marks: Option<MarkDocument>,
    details: Details,
    /// The identifiers of all programs that can be seen there, in case that the window cannot be captured by itself.
    others: Vec<String>,
    keeper: Keeper,
    /// The history does not have it yet.
    is_new: bool,
}

impl Work {
    fn run(mut self, mail: &Mailbox) {
        if let Some(window) = self.window.take() {
            match self.capture(window.get()) {
                Some(shot) => self.shot = shot,
                None => self.details.programs = Some(std::mem::take(&mut self.others)),
            }
        }
        // The history keeps the picture and the marks apart, so that they can be changed later.
        let original = self.marks.is_some().then(|| self.shot.clone());
        if let Some(marks) = &self.marks
            && let Err(error) = flatten(&mut self.shot, marks)
        {
            // Something may be covered by them, so nobody gets an image without them.
            let failure = Failure { text: "error.capture", detail: error.to_string() };
            return mail.post(Arrival::Image(Box::new(self.delivery), Err(failure)));
        }
        match self.delivery.wish {
            Wish::Copy | Wish::Save => self.hand_out(original, mail),
            Wish::Pin => {
                let Delivery { origin, monitor, translation, .. } = self.delivery;
                let (shot, details) = (self.shot.clone(), self.details.clone());
                let image = Pinned { shot, origin, monitor, details, capture: None };
                let keep: Keep = Box::new(move || self.keep(original.as_ref().unwrap_or(&self.shot)));
                mail.run(move |app| {
                    app.pin_and_keep(image, Some(keep))?;
                    translation.map_or(Ok(()), |number| app.end_translation(number))
                });
            }
            Wish::Read => {
                let (origin, monitor) = (self.delivery.origin, self.delivery.monitor);
                mail.run(move |app| app.read(self.shot, origin, monitor));
            }
            Wish::Translate => {
                let (place, monitor) = (Spot::Home(self.delivery.origin), self.delivery.monitor);
                let (content, details) = (Content::new(self.shot), self.details);
                mail.run(move |app| app.translate(content, details, place, monitor));
            }
            Wish::Edit => {
                let Delivery { monitor, translation, .. } = self.delivery;
                // The editor gets a capture of its own in any case.
                self.is_new = true;
                let capture = self.keep(original.as_ref().unwrap_or(&self.shot));
                mail.run(move |app| match capture {
                    Some(capture) => {
                        app.show_in_studio(StudioWindow::Editor, Some(capture))?;
                        translation.map_or(Ok(()), |number| app.end_translation(number))
                    }
                    None => app.tell(texts::HISTORY_OPEN_FAILED.get(), monitor),
                });
            }
            // These need no picture of what was there before.
            Wish::Roll | Wish::Record => {}
        }
    }

    /// Keeps a capture as it was before anything was drawn on it, unless it is there already.
    fn keep(&self, original: &Shot) -> Option<String> {
        if !self.is_new {
            return None;
        }
        let preview = self.preview();
        let capture = Capture {
            kind: self.details.kind,
            shot: original,
            marks: self.marks.as_ref(),
            style: self.look,
            source: &self.details.source,
            programs: self.details.programs.as_deref(),
            preview: &preview,
        };
        self.keeper.keep(&capture, &self.settings)
    }

    fn hand_out(self, original: Option<Shot>, mail: &Mailbox) {
        let size = (self.shot.width, self.shot.height);
        let image = self.finish();
        let is_there = image.is_ok();
        let kept = image.as_ref().ok().and_then(|image| image.kept.as_ref()).map(|kept| kept.image.clone());
        let (delivery, wish) = (Box::new(self.delivery.clone()), self.delivery.wish);
        mail.post(Arrival::Image(delivery.clone(), image.map(Box::new)));
        // The file comes last: whatever goes wrong with it, the image is on the clipboard and in the thumbnail.
        if is_there && wish == Wish::Save {
            let style = self.style.clone();
            let order = output::destination(&self.settings, &self.surroundings, &self.details.source, size);
            let order = order.map(|file| Order { style, for_clipboard: false, file: Some(file), thumbnail: None });
            let result = order.and_then(|order| output::finish(self.shot.clone(), &order));
            mail.post(Arrival::Saved(delivery, result));
        }
        // Nobody waits for the history.
        if is_there && let Some(capture) = self.keep(original.as_ref().unwrap_or(&self.shot)) {
            mail.run(move |app| {
                let left = match kept {
                    Some(image) => app.thumbnails.remember(&app.easel, &image, capture)?,
                    None => Some(capture),
                };
                // There is no thumbnail, so nobody can open it, unless it is in the history for good.
                left.iter().for_each(|capture| app.keeper.forget(capture));
                Ok(())
            });
        }
    }

    /// The finished image in small, for the history.
    fn preview(&self) -> Vec<u8> {
        let order = Order { style: self.style.clone(), for_clipboard: false, file: None, thumbnail: Some(PREVIEW) };
        let small = output::finish(self.shot.clone(), &order).ok().and_then(|finished| finished.thumbnail);
        small.and_then(|small| png(&small)).unwrap_or_default()
    }

    /// The window by itself, if it is still the one that was selected.
    fn capture(&self, window: HWND) -> Option<Shot> {
        windows::core::init_mta().ok()?;
        let (pixels, size) = photograph_window(&self.gpu, window).ok()?;
        let (width, height) = (u32::try_from(size.width).ok()?, u32::try_from(size.height).ok()?);
        let is_same = width.abs_diff(self.shot.width) <= 2 && height.abs_diff(self.shot.height) <= 2;
        let is_shaped = has_transparent_corner(&pixels, width as usize);
        is_same.then_some(Shot { pixels, width, height, scale: self.shot.scale, is_shaped })
    }

    fn finish(&self) -> std::result::Result<Image, Failure> {
        let size = (self.shot.width, self.shot.height);
        let wants_thumbnail = self.delivery.thumbnail.is_none() && self.settings.get(&key::SHOW_THUMBNAIL);
        let room = wants_thumbnail.then(|| largest(self.scale));
        // The card of a thumbnail has round corners and a shadow itself. A second shadow in it would look like a frame.
        let is_bare = self.look == OutputStyle::Transparent;
        let order =
            Order { style: self.style.clone(), for_clipboard: true, file: None, thumbnail: room.filter(|_| !is_bare) };
        let kept = if wants_thumbnail {
            let name = output::file_name(&self.settings, &self.surroundings, &self.details.source, size);
            Kept::new(&self.thumbnails, &name, &self.shot, self.style.clone(), self.details.clone(), None).ok()
        } else {
            None
        };
        let mut finished = output::finish(self.shot.clone(), &order)?;
        if let Some(room) = room.filter(|_| is_bare) {
            let style = Style::new(&self.settings, &self.surroundings, Some(OutputStyle::Plain));
            let order = Order { style, for_clipboard: false, file: None, thumbnail: Some(room) };
            finished.thumbnail = output::finish(self.shot.clone(), &order)?.thumbnail;
        }
        let kept = kept.filter(|kept| kept.finish(&finished.png).is_ok());
        let failed = |error: Error| Failure { text: "error.capture", detail: error.to_string() };
        Ok(Image { parcel: Parcel::new(&finished.png, &finished.bitmap).map_err(failed)?, finished, kept })
    }
}

fn png(picture: &Thumbnail) -> Option<Vec<u8>> {
    let (width, height) = (picture.width as usize, picture.height as usize);
    let image = screenshot_image::Image::new(&picture.pixels, width, height, width * 4).ok()?;
    let options = PngOptions { color_profile: None, pixels_per_point: 0.0, effort: 3 };
    encode_png(&image, None, &options).ok()
}

/// Paints the marks into a picture for good.
fn flatten(shot: &mut Shot, marks: &MarkDocument) -> Result<()> {
    let size = (shot.width as usize, shot.height as usize);
    let pixels = std::mem::take(&mut shot.pixels);
    let wrong = || Error::new(E_FAIL, "the picture has another size");
    let mut picture = Picture::new(size.0, size.1, pixels).ok_or_else(wrong)?;
    // The marks move to their place in a copy, because painting them asks for more than reading.
    let mut marks = marks.placed(0.0, 0.0, size.0 as f64 / shot.scale, size.1 as f64 / shot.scale);
    Painter::new()?.flatten(&mut marks, &mut picture, (0.0, 0.0), shot.scale)?;
    shot.pixels = picture.pixels;
    Ok(())
}

/// Even Windows 11 gives a window square corners when it fills the screen, and all of them when there is no graphics card.
fn has_transparent_corner(pixels: &[u8], width: usize) -> bool {
    let last = (pixels.len() / 4).saturating_sub(1);
    let corners = [0, width.saturating_sub(1), last.saturating_sub(width.saturating_sub(1)), last];
    corners.iter().any(|corner| pixels.get(corner * 4 + 3).is_some_and(|&alpha| alpha < 128))
}

impl App {
    pub(super) fn deliver(&mut self, delivery: Delivery, captured: Captured) {
        let Captured { shot, marks, window, kind, style } = captured;
        // Before Windows 11 a window has square corners, and a yellow frame while it is captured by itself.
        let window = window.filter(|_| self.uses_sessions);
        let windows = self.visit.as_ref().map(|visit| visit.windows.as_slice()).unwrap_or_default();
        let others = source::programs_in(delivery.origin, windows);
        let source = window.map(source::of).unwrap_or_else(|| self.source_at(delivery.origin));
        let programs = window.map_or_else(|| others.clone(), source::programs_of);
        let details = Details { kind, source, programs: Some(programs), style };
        let window = window.map(Sendable);
        self.work_on(Work { marks, window, others, ..self.work(delivery, shot, details) });
    }

    /// The same for a picture about which everything is known already. `is_new` says that the history does not have it.
    pub(super) fn deliver_known(&mut self, delivery: Delivery, shot: Shot, details: Details, is_new: bool) {
        self.work_on(Work { is_new, ..self.work(delivery, shot, details) });
    }

    fn work(&self, delivery: Delivery, shot: Shot, details: Details) -> Work {
        let surroundings = self.home.surroundings();
        Work {
            shot,
            window: None,
            gpu: self.easel.gpu.clone(),
            scale: self.slots.get(delivery.monitor).map_or(1.0, |slot| slot.curtain.monitor.scale),
            look: details.style.unwrap_or_else(|| self.settings.get(&key::STYLE)),
            style: Style::new(&self.settings, &surroundings, details.style),
            settings: self.settings.clone(),
            surroundings,
            thumbnails: self.home.thumbnails.clone(),
            marks: None,
            details,
            others: Vec::new(),
            keeper: self.keeper.clone(),
            is_new: true,
            delivery,
        }
    }

    fn work_on(&self, work: Work) {
        let mail = self.mail.0.clone();
        thread::spawn(move || work.run(&mail));
    }

    /// The program whose window has most of an area.
    fn source_at(&self, area: Area) -> Source {
        let content = |area: Area| i64::from(area.width()) * i64::from(area.height());
        let visit = self.visit.as_ref().map(|visit| visit.windows.as_slice()).unwrap_or_default();
        let shared = |window: &&crate::monitors::Window| window.place.shared_with(area).map_or(0, content);
        // Of several that contain all of it, the last one in this order is the one in front.
        let best = visit.iter().rev().filter(|window| shared(window) * 2 > content(area)).max_by_key(shared);
        best.map(|window| source::of(window.handle)).unwrap_or_default()
    }

    pub(super) fn take_image(&mut self, delivery: Delivery, image: std::result::Result<Image, Failure>) -> Result<()> {
        let image = match image {
            Ok(image) => image,
            Err(failure) => return self.explain(&failure, delivery.monitor),
        };
        if delivery.wish == Wish::Copy || self.settings.get(&key::COPY_WHEN_SAVING) {
            // A newer image takes the place of one that is still waiting.
            self.parcel = Some((image.parcel, 0));
            self.put_on_clipboard()?;
        }
        if let Some(window) = delivery.thumbnail {
            return self.thumbnails.finish(&self.easel, window, texts::COPIED.get());
        }
        // A file takes a moment longer, and then that is what there is to hear.
        let words = if delivery.wish == Wish::Save { "" } else { texts::COPIED.get() };
        let (Some(kept), Some(picture)) = (image.kept, image.finished.thumbnail) else {
            self.say_aloud(words);
            return Ok(());
        };
        let monitors = self.monitors();
        let Some(monitor) = monitors.get(delivery.monitor) else { return Ok(()) };
        let image = kept.image.display().to_string();
        let card = Card {
            picture,
            kept,
            monitor: delivery.monitor,
            scale: monitor.scale,
            clip: None,
            is_secret: self.settings.get(&key::EXCLUDE_OWN_WINDOWS),
            is_calm: self.is_calm,
        };
        self.thumbnails.add(&self.easel, card, delivery.origin, &monitors)?;
        self.thumbnails.announce(words);
        self.report.note("kept", &image);
        if let Some(panel) = self.thumbnails.newest().and_then(|window| self.thumbnails.panel(window)) {
            let Area { left, top, right, bottom } = panel.place;
            self.report.say("card", &[left.into(), top.into(), right.into(), bottom.into()]);
        }
        Ok(())
    }

    pub(super) fn take_file(
        &mut self,
        delivery: &Delivery,
        result: std::result::Result<Finished, Failure>,
    ) -> Result<()> {
        let file = match result {
            Ok(finished) => finished.file,
            Err(failure) => return self.explain(&failure, delivery.monitor),
        };
        if let Some(file) = &file {
            self.report.note("saved", &file.display().to_string());
        }
        // The newest thumbnail is the one of this image, unless another one has asked.
        let window = delivery.thumbnail.or_else(|| self.thumbnails.newest());
        match window.and_then(|window| self.thumbnails.panel(window)) {
            Some(panel) => {
                panel.kept.saved = file;
                match delivery.thumbnail {
                    Some(window) => self.thumbnails.finish(&self.easel, window, texts::SAVED.get()),
                    None => {
                        self.thumbnails.announce(texts::SAVED.get());
                        Ok(())
                    }
                }
            }
            None => self.tell(texts::SAVED.get(), delivery.monitor),
        }
    }

    pub(super) fn act_on_thumbnail(&mut self, window: HWND, action: Action) -> Result<()> {
        // All others show something else, which gets the keyboard by itself.
        if matches!(action, Action::Close | Action::Delete | Action::Pin | Action::Read | Action::Translate) {
            keyboard::give_back(window);
        }
        let Some(panel) = self.thumbnails.panel(window) else { return Ok(()) };
        let kept = panel.kept.clone();
        let monitor = panel.monitor;
        let wish = match action {
            Action::Copy if kept.is_movie => {
                self.copy_movie(kept.image)?;
                return self.thumbnails.finish(&self.easel, window, texts::COPIED.get());
            }
            Action::Trim => {
                self.close_thumbnail(window)?;
                return self.show_movie_in_studio(&kept.image);
            }
            Action::Delete => {
                thread::spawn(move || recycle(&kept.image));
                return self.close_thumbnail(window);
            }
            Action::Copy => Wish::Copy,
            Action::Save => Wish::Save,
            Action::Pin | Action::Read | Action::Translate => return self.use_thumbnail(window, action),
            Action::Edit => {
                let Some(capture) = panel.kept.capture.take() else { return Ok(()) };
                self.close_thumbnail(window)?;
                return self.show_in_studio(StudioWindow::Editor, Some(capture));
            }
            Action::Open => {
                open(kept.file());
                return self.close_thumbnail(window);
            }
            Action::Reveal => {
                reveal(kept.file());
                return self.close_thumbnail(window);
            }
            Action::Share => {
                let (mail, window) = (self.mail.0.clone(), Sendable(window));
                thread::spawn(move || mail.post(Arrival::Shareable(window, shareable(kept.file()).map(Sendable))));
                return Ok(());
            }
            Action::Close => return self.close_thumbnail(window),
        };
        let delivery = Delivery { thumbnail: Some(window), ..Delivery::new(wish, monitor, Area::default()) };
        let delivery = Box::new(delivery);
        let (mail, settings, surroundings) = (self.mail.0.clone(), self.settings.clone(), self.home.surroundings());
        thread::spawn(move || {
            if wish == Wish::Save {
                return mail.post(Arrival::Saved(delivery, kept.save(&settings, &surroundings)));
            }
            let image = |parcel| Box::new(Image { parcel, finished: Finished::default(), kept: None });
            mail.post(Arrival::Image(delivery, kept.parcel().map(image)));
        });
        Ok(())
    }

    pub(super) fn close_thumbnail(&mut self, window: HWND) -> Result<()> {
        self.report.say("card-closed", &[now()]);
        let monitors = self.monitors();
        self.thumbnails.close(&self.easel, window, &monitors)
    }

    pub(super) fn monitors(&self) -> Vec<Monitor> {
        self.slots.iter().map(|slot| slot.curtain.monitor.clone()).collect()
    }

    /// Puts the image on the clipboard, or tries again in a moment.
    pub(super) fn put_on_clipboard(&mut self) -> Result<()> {
        let Some((parcel, tries)) = self.parcel.take() else { return Ok(()) };
        if self.leaves_clipboard {
            self.report.say("copied", &[now(), 0]);
            return Ok(());
        }
        match parcel.deliver(self.window) {
            Ok(result) => {
                result?;
                self.report.say("copied", &[now(), i64::from(tries)]);
            }
            Err(_) if tries == MOST_TRIES => return Err(Error::new(E_FAIL, "nobody gives the clipboard free")),
            Err(parcel) => {
                self.parcel = Some((parcel, tries + 1));
                // SAFETY: A timer of this window.
                unsafe { SetTimer(Some(self.window), AGAIN_TIMER, AGAIN, None) };
            }
        }
        Ok(())
    }

    /// Tells the user what went wrong.
    pub(super) fn explain(&mut self, failure: &Failure, monitor: usize) -> Result<()> {
        self.report.note("failure", &failure.to_string());
        let folder = self.settings.get(&key::SAVE_FOLDER);
        let folder =
            if folder.is_empty() { self.home.surroundings().save_folder } else { std::path::PathBuf::from(folder) };
        let name = folder.file_name().unwrap_or(folder.as_os_str()).to_string_lossy().into_owned();
        let text = Text::by_key(failure.text).unwrap_or(texts::CAPTURE_FAILED).with(&name);
        self.tell(&text, monitor)
    }

    /// A few words at the bottom of a monitor.
    pub(super) fn tell(&mut self, text: &str, monitor: usize) -> Result<()> {
        self.say_on(text, None, monitor)
    }

    /// The same with a button, if there is a page in the settings of Windows that helps.
    pub(super) fn tell_more(&mut self, (text, page): (Text, Option<Page>), monitor: usize) -> Result<()> {
        self.say_on(text.get(), page.map(Offer::Page), monitor)
    }

    pub(super) fn say_on(&mut self, text: &str, offer: Option<Offer>, monitor: usize) -> Result<()> {
        let Some(slot) = self.slots.get(monitor).or(self.slots.first()) else { return Ok(()) };
        let (monitor, is_secret) = (&slot.curtain.monitor, self.settings.get(&key::EXCLUDE_OWN_WINDOWS));
        let notice = match offer {
            Some(offer) => Notice::offer(&self.easel, monitor, (text, offer), is_secret, self.is_calm)?,
            None => Notice::words(&self.easel, monitor, text, is_secret, self.is_calm)?,
        };
        notice.announce();
        self.notice = Some(notice);
        self.report.note("told", text);
        self.wait_for_reader(offer.is_some(), text);
        Ok(())
    }

    /// The notice goes as soon as it can be read, and whoever wants to use its button has to get there first.
    fn wait_for_reader(&self, has_button: bool, text: &str) {
        let time = reading_time(text) + if has_button { TO_BUTTON } else { 0 };
        let time = if has_button { time.max(patience(0) * 1000) } else { time };
        // SAFETY: A timer of this window.
        unsafe { SetTimer(Some(self.window), NOTICE_TIMER, time, None) };
    }
}
