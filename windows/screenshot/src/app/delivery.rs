//! What becomes of a selection: the clipboard, a file, a thumbnail, and what the user is told about them.

use std::thread;

use screenshot_output::{self as output, Failure, Finished, Order, Shot, Source, Style, Surroundings};
use screenshot_settings::{OutputStyle, Settings, key};
use windows::Win32::Foundation::{E_FAIL, HWND};
use windows::Win32::UI::WindowsAndMessaging::SetTimer;
use windows::core::{Error, Result};

use super::arrivals::{Arrival, Image, Mailbox};
use super::{AGAIN, AGAIN_TIMER, App, MOST_TRIES, NOTICE_TIMER, Sendable};
use crate::freeze::{Gpu, photograph_window};
use crate::geometry::{Area, Size};
use crate::monitors::Monitor;
use crate::notice::{Notice, reading_time};
use crate::output::Parcel;
use crate::report::now;
use crate::source;
use crate::texts::{self, Text};
use crate::thumbnail::{Action, Card, Kept, largest, open, reveal, shareable};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wish {
    Copy,
    Save,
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
    source: Source,
    look: OutputStyle,
    style: Style,
    thumbnails: std::path::PathBuf,
}

impl Work {
    fn run(mut self, mail: &Mailbox) {
        if let Some(shot) = self.window.take().and_then(|window| self.capture(window.get())) {
            self.shot = shot;
        }
        let size = (self.shot.width, self.shot.height);
        let image = self.finish();
        let is_there = image.is_ok();
        let (delivery, wish) = (Box::new(self.delivery.clone()), self.delivery.wish);
        mail.post(Arrival::Image(delivery.clone(), image.map(Box::new)));
        // The file comes last: whatever goes wrong with it, the image is on the clipboard and in the thumbnail.
        if is_there && wish == Wish::Save {
            let order = output::destination(&self.settings, &self.surroundings, &self.source, size).map(|file| Order {
                style: self.style,
                for_clipboard: false,
                file: Some(file),
                thumbnail: None,
            });
            mail.post(Arrival::Saved(delivery, order.and_then(|order| output::finish(self.shot, &order))));
        }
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
            let name = output::file_name(&self.settings, &self.surroundings, &self.source, size);
            Kept::new(&self.thumbnails, &name, &self.shot, self.style.clone(), self.source.clone()).ok()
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

/// Even Windows 11 gives a window square corners when it fills the screen, and all of them when there is no graphics card.
fn has_transparent_corner(pixels: &[u8], width: usize) -> bool {
    let last = (pixels.len() / 4).saturating_sub(1);
    let corners = [0, width.saturating_sub(1), last.saturating_sub(width.saturating_sub(1)), last];
    corners.iter().any(|corner| pixels.get(corner * 4 + 3).is_some_and(|&alpha| alpha < 128))
}

impl App {
    /// `window` is one that was selected as a whole.
    pub(super) fn deliver(
        &mut self,
        delivery: Delivery,
        pixels: Vec<u8>,
        size: Size,
        window: Option<HWND>,
        style: Option<OutputStyle>,
    ) {
        let monitor = &self.slots[delivery.monitor].curtain.monitor;
        let scale = monitor.scale;
        let surroundings = self.home.surroundings();
        // Before Windows 11 a window has square corners, and a yellow frame while it is captured by itself.
        let window = window.filter(|_| self.uses_sessions);
        let work = Work {
            shot: Shot {
                pixels,
                width: size.width as u32,
                height: size.height as u32,
                scale: scale.into(),
                is_shaped: false,
            },
            source: window.map(source::of).unwrap_or_else(|| self.source_at(delivery.origin)),
            window: window.map(Sendable),
            gpu: self.easel.gpu.clone(),
            scale,
            look: style.unwrap_or_else(|| self.settings.get(&key::STYLE)),
            style: Style::new(&self.settings, &surroundings, style),
            settings: self.settings.clone(),
            surroundings,
            thumbnails: self.home.thumbnails.clone(),
            delivery,
        };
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
        let (Some(kept), Some(picture)) = (image.kept, image.finished.thumbnail) else { return Ok(()) };
        let monitors = self.monitors();
        let Some(monitor) = monitors.get(delivery.monitor) else { return Ok(()) };
        let image = kept.image.display().to_string();
        let card = Card {
            picture,
            kept,
            monitor: delivery.monitor,
            scale: monitor.scale,
            is_secret: self.settings.get(&key::EXCLUDE_OWN_WINDOWS),
            is_calm: self.is_calm,
        };
        self.thumbnails.add(&self.easel, card, delivery.origin, &monitors)?;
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
                if let Some(window) = delivery.thumbnail {
                    self.thumbnails.finish(&self.easel, window, texts::SAVED.get())?;
                }
                Ok(())
            }
            None => self.tell(texts::SAVED.get(), delivery.monitor),
        }
    }

    pub(super) fn act_on_thumbnail(&mut self, window: HWND, action: Action) -> Result<()> {
        let Some(panel) = self.thumbnails.panel(window) else { return Ok(()) };
        let kept = panel.kept.clone();
        let monitor = panel.monitor;
        let wish = match action {
            Action::Copy => Wish::Copy,
            Action::Save => Wish::Save,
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
        let delivery = Box::new(Delivery { wish, monitor, origin: Area::default(), thumbnail: Some(window) });
        let (mail, settings, surroundings) = (self.mail.0.clone(), self.settings.clone(), self.home.surroundings());
        thread::spawn(move || {
            let gone = |error: std::io::Error| Failure { text: "error.capture", detail: error.kind().to_string() };
            let order =
                |file| Order { style: kept.style.clone(), for_clipboard: wish == Wish::Copy, file, thumbnail: None };
            match (wish, kept.shot().map_err(gone)) {
                (Wish::Save, shot) => {
                    let result = shot.and_then(|shot| {
                        let size = (shot.width, shot.height);
                        let file = output::destination(&settings, &surroundings, &kept.source, size)?;
                        output::finish(shot, &order(Some(file)))
                    });
                    mail.post(Arrival::Saved(delivery, result));
                }
                (Wish::Copy, shot) => {
                    let image = shot.and_then(|shot| output::finish(shot, &order(None))).and_then(|finished| {
                        let failed = |error: Error| Failure { text: "error.capture", detail: error.to_string() };
                        let parcel = Parcel::new(&finished.png, &finished.bitmap).map_err(failed)?;
                        Ok(Image { parcel, finished, kept: None })
                    });
                    mail.post(Arrival::Image(delivery, image.map(Box::new)));
                }
            }
        });
        Ok(())
    }

    fn close_thumbnail(&mut self, window: HWND) -> Result<()> {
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
        let Some(slot) = self.slots.get(monitor).or(self.slots.first()) else { return Ok(()) };
        let is_secret = self.settings.get(&key::EXCLUDE_OWN_WINDOWS);
        self.notice = Some(Notice::words(&self.easel, &slot.curtain.monitor, text, is_secret, self.is_calm)?);
        self.report.note("told", text);
        // SAFETY: A timer of this window.
        unsafe { SetTimer(Some(self.window), NOTICE_TIMER, reading_time(text), None) };
        Ok(())
    }
}
