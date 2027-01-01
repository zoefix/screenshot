//! Pinned images: where they come from, and what can be done with them.

use std::thread;

use screenshot_output::{self as output, Failure, Order, Shot, Style, shrunk};
use screenshot_settings::{StudioWindow, key};
use windows::Win32::UI::WindowsAndMessaging::{MSG, SetTimer, WM_RBUTTONUP};
use windows::core::Result;

use super::{App, CHANGED, REST, REST_TIMER, RESTS};
use crate::commands::Command;
use crate::geometry::{Area, Point, Size};
use crate::monitors::{self, Monitor};
use crate::output::{Original, Parcel, copied_picture};
use crate::pin::{Deed, New, Screen, fitting};
use crate::resident::accent;
use crate::texts;

/// An image that is going to stay in front of everything.
#[derive(Debug, Clone)]
pub struct Pinned {
    /// As it was selected, with all marks in it, but without the look.
    pub shot: Shot,
    /// Where it was on the desktop.
    pub origin: Area,
    pub monitor: usize,
    /// The one in the history.
    pub capture: Option<String>,
}

fn gone(error: &std::io::Error) -> Failure {
    Failure { text: "error.capture", detail: error.kind().to_string() }
}

/// An image with as many pixels as the monitor has room for.
fn reduced(shot: &Shot, size: (u32, u32)) -> Option<Shot> {
    let row = shot.width as usize * 4;
    let read =
        |y: usize, line: &mut [[u8; 4]]| line.as_flattened_mut().copy_from_slice(&shot.pixels[y * row..][..row]);
    let pixels = shrunk((shot.width, shot.height), size, read)?;
    Some(Shot { pixels, width: size.0, height: size.1, scale: shot.scale, is_shaped: shot.is_shaped })
}

/// Where a picture goes that comes from nowhere on the screen: into the middle of a monitor.
fn in_the_middle(shot: &Shot, monitor: &Monitor) -> Area {
    let room = monitor.work.moved(monitor.place.left, monitor.place.top);
    let scale = f64::from(monitor.scale);
    let size = fitting((shot.width, shot.height), shot.scale, room.size(), scale).unwrap_or((shot.width, shot.height));
    let side = |pixels: u32| (f64::from(pixels) / shot.scale * scale).round() as i32;
    let size = Size { width: side(size.0), height: side(size.1) };
    let (x, y) = ((room.width() - size.width) / 2, (room.height() - size.height) / 2);
    Area::new(room.origin().moved(x, y), size)
}

impl App {
    pub(super) fn pin(&mut self, image: Pinned) -> Result<()> {
        let monitors = self.monitors();
        let Some(monitor) = monitors.get(image.monitor).or(monitors.first()) else { return Ok(()) };
        let Pinned { shot, origin, monitor: index, capture } = image;
        let scale = f64::from(monitor.scale);
        // Nothing is larger than the screen, and none of what cannot be seen is kept.
        if let Some(size) = fitting((shot.width, shot.height), shot.scale, monitor.work.size(), scale) {
            let mail = self.mail.0.clone();
            let corner = origin.kept_within(monitor.work.moved(monitor.place.left, monitor.place.top)).origin();
            thread::spawn(move || {
                if let Some(shot) = reduced(&shot, size) {
                    let origin = Area::new(corner, origin.size());
                    mail.run(move |app| app.pin(Pinned { shot, origin, monitor: index, capture }));
                }
            });
            return Ok(());
        }
        let new = New {
            original: Original::new(shot),
            origin: origin.origin(),
            screen: Screen { id: monitor.handle.0.addr(), place: monitor.place, scale },
            style: Style::new(&self.settings, &self.home.surroundings(), None),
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
        // While a menu is open, nobody hears that something has arrived.
        if message.message == WM_RBUTTONUP { self.receive() } else { Ok(()) }
    }

    fn act_on_pin(&mut self, message: &MSG, deed: Deed) -> Result<()> {
        if deed == Deed::Closed {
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
        let (original, style, capture) = (pin.original.clone(), pin.style.clone(), pin.capture.clone());
        let (place, middle) = (pin.pose.place(), pin.pose.middle_pixel());
        let monitor = self.monitor_at(middle);
        match (deed, capture) {
            (Deed::Edit, Some(capture)) => self.show_in_studio(StudioWindow::Editor, Some(capture)),
            // It is not in the history, so the editor gets it as something new.
            (Deed::Edit, None) => {
                self.with_shot(original, monitor, |app, shot| app.import(shot));
                Ok(())
            }
            // Later the words light up in the image itself, where they can be selected. This is the place for it: the
            // pin is still there, and `place` is where its pixels are on the desktop.
            (Deed::Read, _) => {
                self.with_shot(original, monitor, move |app, shot| app.read(shot, place, monitor));
                Ok(())
            }
            _ => {
                self.copy_pin(original, style, monitor);
                Ok(())
            }
        }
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
                let failed =
                    |error: windows::core::Error| Failure { text: "error.capture", detail: error.to_string() };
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

    /// The number of the monitor with a point of the desktop, or the first one.
    fn monitor_at(&self, point: Point) -> usize {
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

    /// Opens, pins or reads the image on the clipboard: `import`, `pin` or `read`.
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
        match command {
            Command::ClipboardPin => self.pin(Pinned { shot, origin, monitor: index, capture: None }),
            Command::ClipboardText => self.read(shot, origin, index),
            _ => self.import(shot),
        }
    }
}
