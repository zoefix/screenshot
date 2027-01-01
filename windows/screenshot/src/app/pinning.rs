//! Pinned images: where they come from, and what can be done with them.

use std::thread;

use screenshot_output::{self as output, Failure, Order, Shot, Source, Style, shrunk};
use screenshot_reading::{Problem, Reading};
use screenshot_settings::{StudioWindow, key};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{MSG, SetTimer, WM_TIMER};
use windows::core::Result;

use super::{App, CHANGED, REST, REST_TIMER, RESTS, Sendable};
use crate::commands::Command;
use crate::geometry::{Area, Point, Size};
use crate::history::Details;
use crate::monitors::{self, Monitor};
use crate::output::{Original, Parcel, copied_picture};
use crate::pin::{Deed, New, Screen, fitting};
use crate::reading::open_page;
use crate::report::now;
use crate::resident::accent;
use crate::texts;
use crate::thumbnail::Action;
use crate::translation::{Content, Spot};

/// An image that is going to stay in front of everything.
#[derive(Debug, Clone)]
pub struct Pinned {
    /// As it was selected, with all marks in it, but without the look.
    pub shot: Shot,
    /// Where it was on the desktop.
    pub origin: Area,
    pub monitor: usize,
    pub details: Details,
    /// The one in the history, if it is there already.
    pub capture: Option<String>,
}

/// Writes an image into the history, and returns its identifier there.
pub type Keep = Box<dyn FnOnce() -> Option<String> + Send>;

fn gone(error: &std::io::Error) -> Failure {
    Failure { text: "error.capture", detail: error.kind().to_string() }
}

/// An image with as many pixels as the monitor has room for.
fn reduced(shot: &Shot, size: (u32, u32)) -> Option<Shot> {
    let row = shot.width as usize * 4;
    let read = |y: usize, line: &mut [[u8; 4]]| line.as_flattened_mut().copy_from_slice(&shot.pixels[y * row..][..row]);
    let pixels = shrunk((shot.width, shot.height), size, read)?;
    Some(Shot { pixels, width: size.0, height: size.1, scale: shot.scale, is_shaped: shot.is_shaped })
}

/// How large an image with so many pixels is on a monitor, where a point may have another number of them.
fn shown((width, height): (u32, u32), scale: f64, screen_scale: f64) -> Size {
    let side = |pixels: u32| (f64::from(pixels) / scale * screen_scale).round() as i32;
    Size { width: side(width), height: side(height) }
}

/// Where a picture goes that comes from nowhere on the screen: into the middle of a monitor.
fn in_the_middle(shot: &Shot, monitor: &Monitor) -> Area {
    let (room, scale) = (free(monitor), f64::from(monitor.scale));
    let all = (shot.width, shot.height);
    let size = shown(fitting(all, shot.scale, room.size(), scale).unwrap_or(all), shot.scale, scale);
    let (x, y) = ((room.width() - size.width) / 2, (room.height() - size.height) / 2);
    Area::new(room.origin().moved(x, y), size)
}

/// The part of the desktop that a monitor has for windows.
fn free(monitor: &Monitor) -> Area {
    monitor.work.moved(monitor.place.left, monitor.place.top)
}

impl App {
    pub(super) fn pin(&mut self, image: Pinned) -> Result<()> {
        self.pin_and_keep(image, None)
    }

    /// The image is on the screen before `keep` begins, because nobody wants to wait for the history.
    pub(super) fn pin_and_keep(&mut self, image: Pinned, keep: Option<Keep>) -> Result<()> {
        let monitors = self.monitors();
        let Some(monitor) = monitors.get(image.monitor).or(monitors.first()) else { return Ok(()) };
        let Pinned { shot, origin, monitor: index, details, capture } = image;
        let scale = f64::from(monitor.scale);
        // Nothing is larger than the screen, and none of what cannot be seen is kept.
        if let Some(size) = fitting((shot.width, shot.height), shot.scale, monitor.work.size(), scale) {
            let mail = self.mail.0.clone();
            let origin = Area::new(origin.origin(), shown(size, shot.scale, scale)).kept_within(free(monitor));
            thread::spawn(move || {
                let shot = reduced(&shot, size);
                mail.run(move |app| match shot {
                    Some(shot) => app.pin_and_keep(Pinned { shot, origin, monitor: index, details, capture }, keep),
                    None => app.tell(texts::CAPTURE_FAILED.get(), index),
                });
            });
            return Ok(());
        }
        let new = New {
            original: Original::new(shot),
            origin: origin.origin(),
            screen: Screen { id: monitor.handle.0.addr(), place: monitor.place, scale },
            style: Style::new(&self.settings, &self.home.surroundings(), None),
            details,
            capture,
            accent: accent(),
            is_secret: self.settings.get(&key::EXCLUDE_OWN_WINDOWS),
            is_calm: self.is_calm,
        };
        let original = new.original.clone();
        let Some((id, place)) = self.pins.add(&self.easel, new)? else {
            return self.tell(texts::CAPTURE_FAILED.get(), index);
        };
        // It is on the screen, so there is time for the file. Without one the pixels stay in memory.
        let (mail, folder) = (self.mail.0.clone(), self.home.thumbnails.clone());
        thread::spawn(move || {
            if let Ok(stowed) = original.stowed(&folder) {
                drop(original);
                mail.run(move |app| {
                    app.pins.stow(id, stowed);
                    app.rest_soon();
                    Ok(())
                });
            }
            if let Some(capture) = keep.and_then(|keep| keep()) {
                mail.run(move |app| {
                    // Somebody may have closed the image meanwhile.
                    app.pins.remember(id, capture).iter().for_each(|capture| app.keeper.forget(capture));
                    Ok(())
                });
            }
        });
        let Area { left, top, right, bottom } = place;
        self.report.say("pinned", &[left.into(), top.into(), right.into(), bottom.into()]);
        // Nothing on the image tells what the mouse does with it, so the first one comes with a few words.
        if id == 1 { self.tell(texts::PIN_HELP.get(), index) } else { Ok(()) }
    }

    /// Gives back what was only needed for a moment, as soon as the system has let go of it as well.
    pub(super) fn rest_soon(&mut self) {
        self.rests = RESTS;
        // SAFETY: A timer of this window.
        unsafe { SetTimer(Some(self.window), REST_TIMER, REST, None) };
    }

    pub(super) fn pin_input(&mut self, message: &MSG) -> Result<()> {
        if message.message == CHANGED {
            self.pins.wait_for_monitors(message.hwnd);
            return Ok(());
        }
        if let Some(deed) = self.pins.input(&self.easel, message)? {
            self.act_on_pin(message, deed)?;
        }
        // While a menu is open, nobody hears that something has arrived. The mouse and the keys can have opened one.
        if message.message == WM_TIMER { Ok(()) } else { self.receive() }
    }

    fn act_on_pin(&mut self, message: &MSG, deed: Deed) -> Result<()> {
        if deed == Deed::Closed {
            self.pins.take_gone().iter().for_each(|capture| self.keeper.forget(capture));
            self.report.say("unpinned", &[self.pins.count() as i64]);
            self.rest_soon();
            return Ok(());
        }
        if deed == Deed::Sharpen {
            if let Some(sharper) = self.pins.sharper(message.hwnd) {
                let mail = self.mail.0.clone();
                thread::spawn(move || {
                    if let Some(looks) = sharper.run() {
                        mail.run(move |app| {
                            if let Some(place) = app.pins.sharpen(&app.easel, sharper.id, &looks)? {
                                let Area { left, top, right, bottom } = place;
                                app.report.say("sharp", &[left.into(), top.into(), right.into(), bottom.into()]);
                            }
                            app.rest_soon();
                            Ok(())
                        });
                    }
                });
            }
            return Ok(());
        }
        let Some(pin) = self.pins.pin(message.hwnd) else { return Ok(()) };
        let (original, style) = (pin.original.clone(), pin.style.clone());
        let monitor = self.monitor_at(pin.pose.middle_pixel());
        match deed {
            Deed::Edit => match self.pins.share(message.hwnd) {
                Some(capture) => return self.show_in_studio(StudioWindow::Editor, Some(capture)),
                // It is not in the history, so the editor gets it as something new.
                None => self.with_shot(original, monitor, |app, shot| app.import(shot)),
            },
            Deed::Read => return self.read_pin(message.hwnd, original, monitor),
            Deed::Translate => {
                let (details, place) = (pin.details.clone(), Spot::Over(pin.pose.place()));
                self.with_shot(original, monitor, move |app, shot| {
                    app.translate(Content::new(shot), details, place, monitor)
                });
            }
            Deed::CopyText(text) => {
                self.copy_words(&text)?;
                return self.tell(texts::READ_COPIED.get(), monitor);
            }
            Deed::Open(page) => open_page(&page),
            Deed::Save => self.save_pin(original, style, pin.details.source.clone(), monitor),
            _ => self.copy_pin(original, style, monitor),
        }
        Ok(())
    }

    /// Reads a pinned image right where it is. Somebody may end that at any time, and then nobody hears of it any more.
    fn read_pin(&mut self, window: HWND, original: Original, monitor: usize) -> Result<()> {
        let Some(number) = self.pins.begin_reading(&self.easel, window)? else { return Ok(()) };
        self.report.say("reading", &[now()]);
        let mail = self.mail.0.clone();
        thread::spawn(move || {
            let shot = original.shot();
            mail.run(move |app| match shot {
                Ok(shot) if app.pins.is_reading(number) => {
                    let then = move |app: &mut App, result| app.light_pin(number, result, monitor);
                    let errand = app.desk.ask_while_kept(shot, then);
                    app.pins.wait_for(number, errand);
                    Ok(())
                }
                Ok(_) => Ok(()),
                Err(error) => {
                    app.pins.end_reading(number);
                    app.explain(&gone(&error), monitor)
                }
            });
        });
        Ok(())
    }

    /// The text of a pinned image lights up, and is on the clipboard at once.
    fn light_pin(&mut self, number: u32, result: std::result::Result<Reading, Problem>, monitor: usize) -> Result<()> {
        if !self.pins.is_reading(number) {
            return Ok(());
        }
        let reading = match result {
            Ok(reading) => reading,
            Err(Problem::Stopped) => {
                self.pins.end_reading(number);
                return Ok(());
            }
            Err(problem) => {
                self.report.note("unread", &format!("{problem:?}"));
                self.pins.end_reading(number);
                return self.tell(texts::READ_FAILED.get(), monitor);
            }
        };
        self.report.say("read", &[now(), reading.lines.len() as i64, reading.codes.len() as i64]);
        let text = reading.copied();
        if text.is_empty() {
            self.pins.end_reading(number);
            return self.tell(texts::READ_NOTHING.get(), monitor);
        }
        self.copy_words(&text)?;
        self.pins.light(&self.easel, number, &reading)?;
        self.report.say("lit", &[now()]);
        self.rest_soon();
        self.tell(texts::READ_COPIED.get(), monitor)
    }

    /// Pins, reads or translates the image that a thumbnail stands for, where it was. The thumbnail goes, and with it its
    /// files, so that comes last.
    pub(super) fn use_thumbnail(&mut self, window: HWND, action: Action) -> Result<()> {
        let Some(panel) = self.thumbnails.panel(window) else { return Ok(()) };
        let (kept, origin, monitor) = (panel.kept.clone(), panel.origin, panel.monitor);
        let (mail, window) = (self.mail.0.clone(), Sendable(window));
        thread::spawn(move || {
            let (shot, details) = (kept.shot(), kept.details);
            mail.run(move |app| {
                let (window, monitors) = (window.get(), app.monitors());
                // A pinned image has the capture from now on.
                let panel = app.thumbnails.panel(window).filter(|_| action == Action::Pin && shot.is_ok());
                let capture = panel.and_then(|panel| panel.kept.capture.take());
                app.report.say("card-closed", &[now()]);
                app.thumbnails.close(&app.easel, window, &monitors)?;
                match shot {
                    Ok(shot) => match action {
                        Action::Pin => app.pin(Pinned { shot, origin, monitor, details, capture }),
                        Action::Translate => app.translate(Content::new(shot), details, Spot::Over(origin), monitor),
                        _ => app.read(shot, origin, monitor),
                    },
                    Err(error) => app.explain(&gone(&error), monitor),
                }
            });
        });
        Ok(())
    }

    /// Reads the pixels of a pinned image from their file, which takes a moment, and goes on with them.
    fn with_shot(
        &self,
        original: Original,
        monitor: usize,
        next: impl FnOnce(&mut App, Shot) -> Result<()> + Send + 'static,
    ) {
        let mail = self.mail.0.clone();
        thread::spawn(move || {
            let shot = original.shot();
            mail.run(move |app| match shot {
                Ok(shot) => next(app, shot),
                Err(error) => app.explain(&gone(&error), monitor),
            });
        });
    }

    /// The same way as for a new capture, and with its look.
    fn copy_pin(&self, original: Original, style: Style, monitor: usize) {
        let mail = self.mail.0.clone();
        thread::spawn(move || {
            let order = Order { style, for_clipboard: true, file: None, thumbnail: None };
            let parcel = original.shot().map_err(|error| gone(&error)).and_then(|shot| output::finish(shot, &order));
            let parcel = parcel.and_then(|finished| {
                let failed = |error: windows::core::Error| Failure { text: "error.capture", detail: error.to_string() };
                Parcel::new(&finished.png, &finished.bitmap).map_err(failed)
            });
            mail.run(move |app| match parcel {
                Ok(parcel) => {
                    app.parcel = Some((parcel, 0));
                    app.put_on_clipboard()?;
                    app.tell(texts::COPIED.get(), monitor)
                }
                Err(failure) => app.explain(&failure, monitor),
            });
        });
    }

    /// The same for a file in the folder of the user.
    fn save_pin(&self, original: Original, style: Style, source: Source, monitor: usize) {
        let (mail, settings, surroundings) = (self.mail.0.clone(), self.settings.clone(), self.home.surroundings());
        thread::spawn(move || {
            let result = original.shot().map_err(|error| gone(&error)).and_then(|shot| {
                let size = (shot.width, shot.height);
                let file = output::destination(&settings, &surroundings, &source, size)?;
                output::finish(shot, &Order { style, for_clipboard: false, file: Some(file), thumbnail: None })
            });
            mail.run(move |app| match result {
                Ok(finished) => {
                    if let Some(file) = &finished.file {
                        app.report.note("saved", &file.display().to_string());
                    }
                    app.tell(texts::SAVED.get(), monitor)
                }
                Err(failure) => app.explain(&failure, monitor),
            });
        });
    }

    /// The number of the monitor with a point of the desktop, or the first one.
    pub(super) fn monitor_at(&self, point: Point) -> usize {
        self.slots.iter().position(|slot| slot.curtain.monitor.place.contains(point)).unwrap_or(0)
    }

    /// Hides all of them for a while, or brings them back.
    pub(super) fn show_pins(&mut self, is_shown: bool) -> Result<()> {
        self.pins.show(is_shown);
        Ok(())
    }

    pub(super) fn close_pins(&mut self) -> Result<()> {
        self.pins.close_all(&self.easel)
    }

    /// Opens, pins, reads or translates the image on the clipboard.
    pub(super) fn use_clipboard(&mut self, command: Command) -> Result<()> {
        let (mail, monitor) = (self.mail.0.clone(), self.monitor_at(monitors::pointer()));
        thread::spawn(move || {
            let picture = copied_picture().map(output::open_picture);
            mail.run(move |app| match picture {
                None => app.tell(texts::OPEN_NOTHING.get(), monitor),
                Some(Err(failure)) => app.explain(&failure, monitor),
                Some(Ok(shot)) => app.use_picture(command, shot, monitor),
            });
        });
        Ok(())
    }

    fn use_picture(&mut self, command: Command, shot: Shot, index: usize) -> Result<()> {
        let monitors = self.monitors();
        let Some(monitor) = monitors.get(index).or(monitors.first()) else { return Ok(()) };
        let origin = in_the_middle(&shot, monitor);
        let details = Details::imported();
        match command {
            Command::ClipboardPin => self.pin(Pinned { shot, origin, monitor: index, details, capture: None }),
            Command::ClipboardText => self.read(shot, origin, index),
            Command::ClipboardTranslate => self.translate(Content::new(shot), details, Spot::Middle, index),
            _ => self.import(shot),
        }
    }
}
