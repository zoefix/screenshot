//! Everything besides selecting an area by hand, once.

use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant};

use windows::Win32::UI::Input::KeyboardAndMouse::{
    VIRTUAL_KEY, VK_ESCAPE, VK_LWIN, VK_OEM_2, VK_RETURN, VK_SHIFT, VK_TAB,
};

use super::hand::{chord, click, drag, move_to, press, press_hot_key, right_click};
use super::picture::Picture;
use super::stage::{self, CARD, ROOM};
use super::watched::Watched;
use crate::app::CLASS;
use crate::commands::Command;
use crate::geometry::{Area, Point, Size};
use crate::keyboard::is_panel;
use crate::monitors::Monitor;
use crate::texts;

pub(super) type Done<T = ()> = Result<T, String>;

pub(super) struct Tour<'a> {
    pub index: usize,
    pub monitor: &'a Monitor,
    pub app: &'a Watched,
    pub pictures: Option<&'a Path>,
}

type Step<'a> = fn(&Tour<'a>) -> Done;
/// All of these need another program, which may not be there.
const RECORDING: &str = "a recording";
/// Once is enough, whatever the monitors are like.
const SUDDEN_END: &str = "a recording after a sudden end";
const LAST_SECONDS: &str = "a recording of the last seconds";
const PANELS: &str = "the panels of Windows";
/// The class of the window with the share panel.
const PANEL: &str = "ApplicationFrameWindow";

/// `index` is the number of the monitor. Takes only the steps with `only` in their name.
pub fn take<'a>(index: usize, monitor: &'a Monitor, app: &'a Watched, pictures: Option<&'a Path>, only: &str) -> Done {
    let tour = Tour { index, monitor, app, pictures };
    let steps: [(&str, Step<'a>); 23] = [
        ("a part of a window", Tour::element),
        ("a window", Tour::window),
        ("the whole monitor", Tour::screen),
        ("the same area again", Tour::repeat),
        ("a file", Tour::file),
        ("the thumbnail", Tour::thumbnail),
        ("the menu of a thumbnail", Tour::choose),
        ("a thumbnail in another program", Tour::drop),
        ("the keys", Tour::keys),
        ("a color", Tour::color),
        ("a size that was typed", Tour::size),
        ("every kind of mark", super::marks::draw),
        ("undoing them", super::marks::undo),
        ("several areas", super::marks::several),
        ("the ruler", super::marks::ruler),
        ("a pinned image", |tour| super::pins::check(tour.index, tour.monitor, tour.app, tour.pictures)),
        ("a long image", |tour| super::long::check(tour.index, tour.monitor, tour.app, tour.pictures)),
        (RECORDING, |tour| super::recording::check(tour)),
        (SUDDEN_END, |tour| super::recording::sudden::check(tour)),
        (LAST_SECONDS, |tour| super::recording::replay::check(tour)),
        ("an open menu", Tour::menu),
        (PANELS, Tour::panels),
        ("a few seconds later", Tour::later),
    ];
    let can_record = super::recording::is_possible();
    let is_possible = |name: &str| {
        let is_wanted = index == 0 || ![SUDDEN_END, LAST_SECONDS, PANELS].contains(&name);
        is_wanted && (can_record || !name.starts_with(RECORDING))
    };
    steps
        .into_iter()
        .filter(|(name, _)| name.contains(only) && is_possible(name))
        .try_for_each(|(name, step)| tour.go(name, step))
}

/// The panel of the system that shares a file. It belongs to Windows and shows the contacts of the user, so this is only for
/// computers that nobody uses. Servers have none.
pub fn share<'a>(monitor: &'a Monitor, app: &'a Watched, pictures: Option<&'a Path>) -> Done {
    Tour { index: 0, monitor, app, pictures }.go("the share panel", Tour::share)
}

impl<'a> Tour<'a> {
    fn go(&self, name: &str, step: Step<'a>) -> Done {
        // Until the last picture has reached its corner. Usually nobody can capture it on its way, but here it is seen.
        sleep(Duration::from_millis(450));
        self.app.forget();
        step(self).map_err(|problem| format!("{name}: {problem}"))?;
        self.app.wait("prepared")?;
        println!("monitor {}: {name} is right", self.index + 1);
        Ok(())
    }
}

impl Tour<'_> {
    pub fn page(&self) -> Area {
        stage::page(self.monitor.place)
    }

    pub fn keep(&self, name: &str) -> Done {
        let Some(folder) = self.pictures else { return Ok(()) };
        sleep(Duration::from_millis(350));
        stage::photograph(self.monitor.place, &folder.join(format!("{} {name}.png", self.index + 1)))
    }

    /// Freezes the monitors and waits until everything on them was found.
    pub fn begin(&self, at: Point) -> Done {
        move_to(at);
        sleep(Duration::from_millis(60));
        press_hot_key();
        self.app.wait(&format!("shown {} ", self.index))?;
        self.app.wait(&format!("elements {} ", self.index))?;
        stage::wait_for_keyboard(CLASS)
    }

    /// The finished image, which has to come within ten seconds.
    pub fn image(&self) -> Done<Picture> {
        self.app.wait("copied")?;
        let file = PathBuf::from(self.app.wait_for_words("kept ")?);
        Picture::read(&file).map_err(|error| format!("the image cannot be read: {error}"))
    }

    pub fn pixels(&self, points: f32) -> i32 {
        (points * self.monitor.scale).round() as i32
    }

    /// The size of an image in the style that the app comes with.
    pub fn with_room(&self, size: Size) -> Size {
        let [top, side, bottom] = ROOM.map(|points| self.pixels(points));
        Size { width: size.width + 2 * side, height: size.height + top + bottom }
    }

    pub fn compare(found: Size, wanted: Size) -> Done {
        let is_near = (found.width - wanted.width).abs() <= 3 && (found.height - wanted.height).abs() <= 3;
        if is_near { Ok(()) } else { Err(format!("the image is {found:?} instead of {wanted:?}")) }
    }

    fn element(&self) -> Done {
        let card = stage::card(self.page());
        let middle = Point::new(card.left + card.width() / 2, card.top + card.height() / 2);
        self.begin(middle)?;
        self.keep("element")?;
        // Something larger, and back again.
        press(VK_TAB);
        let [_, up, count] = self.app.wait("level ")?[..] else { return Err("no level".into()) };
        chord(&[VK_SHIFT, VK_TAB]);
        let [_, down, _] = self.app.wait("level ")?[..] else { return Err("no level".into()) };
        if up <= down || count < 3 {
            return Err(format!("the levels are {down} and {up} of {count}"));
        }
        click();
        sleep(Duration::from_millis(60));
        press(VK_RETURN);
        let image = self.image()?;
        Self::compare(image.size, self.with_room(card.size()))?;
        let color = image.at(image.size.width / 2, image.size.height / 2);
        let is_right = color[..3].iter().zip(CARD).all(|(&a, b)| a.abs_diff(b) <= 2);
        if is_right { Ok(()) } else { Err(format!("the middle is {color:?} instead of {CARD:?}")) }
    }

    fn window(&self) -> Done {
        let page = self.page();
        self.begin(Point::new(page.right - page.width() / 12, page.top + page.height() / 3))?;
        click();
        sleep(Duration::from_millis(60));
        self.keep("window")?;
        press(VK_RETURN);
        let image = self.image()?;
        Self::compare(image.size, self.with_room(page.size()))?;
        // The very corner of the window lies outside of its round shape, whoever has cut it.
        let [top, side, _] = ROOM.map(|points| self.pixels(points));
        let corner = image.at(side, top);
        if corner[3] > 200 { Err(format!("the corner of the window is {corner:?}")) } else { Ok(()) }
    }

    fn screen(&self) -> Done {
        let place = self.monitor.place;
        move_to(Point::new(place.left + place.width() / 3, place.top + place.height() / 3));
        sleep(Duration::from_millis(60));
        self.app.ask(Command::Screen)?;
        self.app.wait(&format!("frozen {} ", self.index))?;
        Self::compare(self.image()?.size, self.with_room(place.size()))
    }

    /// `from` and `to` are parts of the monitor.
    pub fn select(&self, from: (f32, f32), to: (f32, f32)) -> Done<Size> {
        let place = self.monitor.place;
        let at = |(x, y): (f32, f32)| {
            Point::new(place.left + (place.width() as f32 * x) as i32, place.top + (place.height() as f32 * y) as i32)
        };
        self.begin(at(from))?;
        drag(at(from), at(to), || Ok(()))?;
        sleep(Duration::from_millis(40));
        Ok(Area::between(at(from), at(to)).size())
    }

    fn repeat(&self) -> Done {
        let size = self.select((0.3, 0.3), (0.5, 0.5))?;
        press(VK_RETURN);
        Self::compare(self.image()?.size, self.with_room(size))?;
        self.app.wait("prepared")?;
        self.app.ask(Command::Repeat)?;
        self.app.wait(&format!("frozen {} ", self.index))?;
        Self::compare(self.image()?.size, self.with_room(size))
    }

    fn file(&self) -> Done {
        let size = self.select((0.25, 0.3), (0.6, 0.6))?;
        press(VIRTUAL_KEY(b'S'.into()));
        self.app.wait("copied")?;
        let file = PathBuf::from(self.app.wait_for_words("saved ")?);
        let picture = Picture::read(&file).map_err(|error| format!("the file cannot be read: {error}"))?;
        Self::compare(picture.size, self.with_room(size))?;
        // By now the thumbnails are there, too.
        self.keep("thumbnails")
    }

    /// Selects something, and waits for the thumbnail of it.
    fn card(&self) -> Done<Area> {
        self.select((0.25, 0.3), (0.6, 0.6))?;
        press(VK_RETURN);
        self.app.wait("copied")?;
        let place: Vec<i64> = self.app.wait("card ")?;
        let [left, top, right, bottom] = place[..] else { return Err("no place".into()) };
        sleep(Duration::from_millis(500));
        Ok(Area { left: left as i32, top: top as i32, right: right as i32, bottom: bottom as i32 })
    }

    /// The system opens its own panel, which another program shows. Servers have none.
    fn choose(&self) -> Done {
        let card = self.card()?;
        move_to(Point::new(card.left + card.width() / 2, card.top + card.height() / 2));
        right_click();
        sleep(Duration::from_millis(400));
        stage::choose(texts::COPY.get())?;
        self.app.wait("copied").map(|_| ())
    }

    fn share(&self) -> Done {
        let card = self.card()?;
        move_to(Point::new(card.left + card.width() / 2, card.top + card.height() / 2));
        right_click();
        sleep(Duration::from_millis(400));
        self.keep("thumbnail menu")?;
        stage::choose(texts::SHARE.get())?;
        self.app.wait("sharing")?;
        sleep(Duration::from_millis(1500));
        self.keep("share panel")?;
        // The thumbnail goes away by itself meanwhile, but nobody chooses that quickly.
        let page = self.page();
        move_to(Point::new(page.left + 20, page.bottom - 20));
        sleep(Duration::from_secs(9));
        self.keep("share panel later")?;
        if stage::class_in_front() != PANEL {
            return Err(format!("the panel has gone, and the window in front is a {}", stage::class_in_front()));
        }
        stage::close_window_in_front(PANEL)?;
        self.app.ask(Command::Repeat)?;
        self.app.wait("frozen ").map(|_| ())
    }

    /// Whoever it is dropped on gets the image as a file.
    fn drop(&self) -> Done {
        let (card, page) = (self.card()?, self.page());
        let middle = |area: Area| Point::new(area.left + area.width() / 2, area.top + area.height() / 2);
        drag(middle(card), middle(page), || {
            sleep(Duration::from_millis(150));
            Ok(())
        })?;
        let file = PathBuf::from(stage::wait_for_file()?);
        Picture::read(&file).map_err(|error| format!("the file cannot be read: {error}"))?;
        self.app.wait("prepared").map(|_| ())?;
        self.app.ask(Command::Repeat)?;
        self.app.wait("frozen ").map(|_| ())
    }

    /// The buttons come with the pointer, and closing it leaves nothing on the screen.
    fn thumbnail(&self) -> Done {
        let card = self.card()?;
        let middle = Point::new(card.left + card.width() / 2, card.top + card.height() / 2);
        move_to(middle);
        self.keep("thumbnail")?;
        // Somebody looks at it, so it stays.
        move_to(Point::new(card.left + self.pixels(21.0), card.top + self.pixels(21.0)));
        sleep(Duration::from_millis(80));
        click();
        self.app.wait("card-closed")?;
        Ok(())
    }

    /// What the buttons and the keys do is explained.
    fn keys(&self) -> Done {
        self.select((0.3, 0.35), (0.6, 0.6))?;
        let place = self.monitor.place;
        let below = place.top + (place.height() as f32 * 0.6) as i32 + self.pixels(16.0 + 18.0);
        move_to(Point::new(place.left + (place.width() as f32 * 0.45) as i32, below));
        self.keep("explained button")?;
        chord(&[VK_SHIFT, VK_OEM_2]);
        self.keep("keys afterwards")?;
        press(VK_ESCAPE);
        press(VK_ESCAPE);
        self.app.wait("hidden")?;
        self.app.wait("prepared")?;
        self.begin(Point::new(place.left + 9, place.top + 9))?;
        chord(&[VK_SHIFT, VK_OEM_2]);
        self.keep("keys before")?;
        press(VK_ESCAPE);
        press(VK_ESCAPE);
        self.app.wait("hidden")?;
        Ok(())
    }

    fn color(&self) -> Done {
        let card = stage::card(self.page());
        self.begin(Point::new(card.left + card.width() / 3, card.top + card.height() / 2))?;
        press(VIRTUAL_KEY(b'C'.into()));
        let name = self.app.wait_for_words("color ")?;
        let [red, green, blue] = CARD;
        let wanted = format!("#{red:02X}{green:02X}{blue:02X}");
        self.app.wait("told ")?;
        self.keep("notice")?;
        if name == wanted { Ok(()) } else { Err(format!("the color is {name} instead of {wanted}")) }
    }

    fn size(&self) -> Done {
        self.select((0.3, 0.3), (0.4, 0.4))?;
        for letter in b"D320X200" {
            press(VIRTUAL_KEY((*letter).into()));
            sleep(Duration::from_millis(10));
        }
        self.keep("typed")?;
        press(VK_RETURN);
        sleep(Duration::from_millis(40));
        press(VK_RETURN);
        Self::compare(self.image()?.size, self.with_room(Size { width: 320, height: 200 }))
    }

    /// Whoever wants a picture of a menu must not press its keys by accident.
    fn menu(&self) -> Done {
        let page = self.page();
        let at = Point::new(page.left + page.width() / 4, page.top + page.height() / 3);
        stage::open_menu(at)?;
        sleep(Duration::from_millis(400));
        self.begin(at.moved(self.pixels(20.0), self.pixels(20.0)))?;
        self.keep("menu")?;
        press(VK_ESCAPE);
        self.app.wait("hidden")?;
        stage::close_menu();
        Ok(())
    }

    /// Whoever captures the start menu or a panel of Windows needs no mouse for it, although these keep the keyboard.
    fn panels(&self) -> Done {
        let (a, n) = (VIRTUAL_KEY(b'A'.into()), VIRTUAL_KEY(b'N'.into()));
        let mut count = 0;
        for keys in [&[VK_LWIN][..], &[VK_LWIN, a], &[VK_LWIN, n]] {
            chord(keys);
            // Not every Windows has all of them.
            let is_open = (0..30).any(|_| {
                sleep(Duration::from_millis(50));
                is_panel(&stage::class_in_front())
            });
            if !is_open {
                continue;
            }
            sleep(Duration::from_millis(600));
            if count > 0 {
                self.app.wait("prepared")?;
            }
            press_hot_key();
            self.app.wait(&format!("shown {} ", self.index))?;
            (0..4).find_map(|_| stage::wait_for_keyboard(CLASS).ok()).ok_or_else(|| {
                format!("with {} of them, a {} keeps the keyboard", count + 1, stage::class_in_front())
            })?;
            press(VK_ESCAPE);
            self.app.wait("hidden")?;
            sleep(Duration::from_millis(400));
            count += 1;
            if is_panel(&stage::class_in_front()) {
                return Err(format!("number {count} gets the keyboard back, although it is closed"));
            }
        }
        println!("monitor {}: {count} panels of Windows let go of the keyboard", self.index + 1);
        Ok(())
    }

    fn later(&self) -> Done {
        let place = self.monitor.place;
        move_to(Point::new(place.left + place.width() / 3, place.top + place.height() / 3));
        let start = Instant::now();
        // Meanwhile somebody works with another program.
        stage::leave_keyboard()?;
        self.app.ask(Command::Delayed(2))?;
        self.app.wait("counting 2")?;
        self.keep("countdown")?;
        self.app.wait("counting 1")?;
        self.app.wait(&format!("shown {} ", self.index))?;
        let waited = start.elapsed();
        stage::wait_for_keyboard(CLASS)?;
        press(VK_ESCAPE);
        self.app.wait("hidden")?;
        if waited < Duration::from_millis(1900) { Err(format!("only {waited:?} have gone by")) } else { Ok(()) }
    }
}
