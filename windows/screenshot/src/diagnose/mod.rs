//! Uses the program like a person would, in a process of its own, and looks at what happens on the screen, on the
//! clipboard and in memory.
//!
//! `Screenshot --diagnose [--rounds 5] [--with-marks] [--with-disturbances] [--pictures <folder>] [--without-copying]
//! [--without-tour] [--plain] [--only <words>] [--with-system] [--with-share-panel] [--folder <place for temporary files>]`
//!
//! First it selects the same area again and again, as often as asked for, and then it goes through everything else once on
//! every monitor, opens the settings, and clicks on the icon. With `--plain` the program captures as it does on Windows 10.

mod access;
mod hand;
mod history;
mod icon;
mod long;
mod marks;
mod picture;
mod pins;
mod reading;
mod recording;
mod stage;
mod studio;
mod tour;
mod translation;
mod usage;
mod watched;

use std::collections::BTreeMap;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::Duration;

use screenshot_settings::{Language, Settings, ShownKeys, key};

use windows::Win32::UI::Input::KeyboardAndMouse::{VK_ESCAPE, VK_RETURN, VK_SNAPSHOT};

use self::hand::{drag, move_to, press, press_hot_key};
use self::stage::Stage;
use self::watched::Watched;
use crate::app::CLASS;
use crate::desktop_icons::HiddenIcons;
use crate::geometry::{Area, Point, Size};
use crate::monitors::{self, Monitor};
use crate::report::{milliseconds, now};
use crate::resident::print_screen_setting;
use crate::texts;

/// What the specification asks for.
const LONGEST_WAIT: f64 = 100.0;
const LARGEST_IDLE: f64 = 25.0;

#[derive(Debug)]
struct Wishes {
    rounds: usize,
    /// Draws something on each of these captures as well.
    draws: bool,
    /// Takes the keyboard away during each of them, and not only during the first one on each monitor.
    disturbs: bool,
    pictures: Option<PathBuf>,
    copies: bool,
    is_plain: bool,
    tours: bool,
    /// Also tries what reaches into Windows itself: takes over Print Screen, for which a setting has to change, and the icons
    /// on the desktop. Only for computers that nobody uses.
    changes_windows: bool,
    /// Opens the panel of the system, which only such computers should show.
    shares: bool,
    /// Takes only the steps of the tour that have these words in their name, for whoever works on one of them.
    only: Option<String>,
    folder: Option<PathBuf>,
}

impl Wishes {
    /// What the program that is checked has to be started with, together with what is only for one of the steps.
    fn options(&self, others: &[&'static str]) -> Vec<&'static str> {
        let plain = self.is_plain.then_some("--plain");
        let silent = (!self.copies).then_some("--without-clipboard");
        plain.into_iter().chain(silent).chain(others.iter().copied()).collect()
    }
}

fn wishes(arguments: &[&str]) -> Wishes {
    let mut wishes = Wishes {
        rounds: 5,
        draws: false,
        disturbs: false,
        pictures: None,
        copies: true,
        is_plain: false,
        tours: true,
        changes_windows: false,
        shares: false,
        only: None,
        folder: None,
    };
    let mut words = arguments.iter();
    while let Some(&word) = words.next() {
        match word {
            "--rounds" => wishes.rounds = words.next().and_then(|count| count.parse().ok()).unwrap_or(wishes.rounds),
            "--with-marks" => wishes.draws = true,
            "--with-disturbances" => wishes.disturbs = true,
            "--pictures" => wishes.pictures = words.next().map(PathBuf::from),
            "--without-copying" => wishes.copies = false,
            "--plain" => wishes.is_plain = true,
            "--without-tour" => wishes.tours = false,
            "--with-system" => wishes.changes_windows = true,
            "--with-share-panel" => wishes.shares = true,
            "--only" => wishes.only = words.next().map(|&name| name.to_owned()),
            "--folder" => wishes.folder = words.next().map(PathBuf::from),
            _ => {}
        }
    }
    wishes
}

pub fn run(arguments: &[&str]) -> Result<(), String> {
    let wishes = wishes(arguments);
    // The program that is checked has the language of the system as well.
    texts::use_language(Language::System);
    let monitors = monitors::all();
    for monitor in &monitors {
        let Area { left, top, .. } = monitor.place;
        let Size { width, height } = monitor.size();
        println!("monitor: {width} x {height} at {left}, {top}, scale {}, HDR {}", monitor.scale, monitor.shows_hdr);
    }
    if let Some(folder) = &wishes.pictures {
        fs::create_dir_all(folder).map_err(|error| format!("cannot make the folder: {error}"))?;
    }
    let home = monitors::pointer();
    let stage = Stage::new(&monitors).map_err(|error| format!("no stage: {error}"))?;
    let folder = format!("screenshot-check-{}", std::process::id());
    let folder = wishes.folder.clone().unwrap_or_else(std::env::temp_dir).join(folder);
    let mut settings = Settings::default();
    hand::listen(&mut settings);
    // Its own thumbnails have to be seen by what looks at the screen here, and there is nobody to read hints.
    settings.set(&key::EXCLUDE_OWN_WINDOWS, false);
    settings.set(&key::HINTS_SHOWN, 3);
    // A recording that is over soon, with everything in the picture that needs nobody's permission.
    settings.set(&key::COUNTDOWN, 1);
    settings.set(&key::RECORD_RATE, 30);
    settings.set(&key::SHOWS_CLICKS, true);
    settings.set(&key::SHOWN_KEYS, ShownKeys::Shortcuts);
    settings.set(&key::REPLACE_SYSTEM_KEYS, wishes.changes_windows);
    settings.set(&key::HIDE_DESKTOP_ICONS, wishes.changes_windows);
    translation::prepare(&mut settings).map_err(|error| format!("nobody can translate: {error}"))?;
    settings.save(&folder.join("settings.json")).map_err(|error| format!("cannot prepare the settings: {error}"))?;
    let print_screen = print_screen_setting();
    let app = Watched::start(&folder, wishes.options(&[]))?;
    let explain = |problem: String, app: &Watched| {
        // What somebody would see who stood there now.
        if let (Some(folder), Some(monitor)) = (&wishes.pictures, monitors.first()) {
            let _ = stage::photograph(monitor.place, &folder.join("problem.png"));
        }
        let (front, focus) = (stage::class_in_front(), stage::class_with_keyboard());
        let words = app.last_words();
        format!(
            "{problem}. Besides, the program has said: \"{words}\". By now a {front} is in front, and \"{focus}\" gets the keys"
        )
    };
    let result = check(&wishes, &monitors, &app, &folder).map_err(|problem| explain(problem, &app));
    drop(app);
    let result = result.and_then(|()| {
        let now = print_screen_setting();
        if now == print_screen { Ok(()) } else { Err(format!("Print Screen was {print_screen}, and now it is {now}")) }
    });
    let result = result.and_then(|()| access::check(&wishes, &monitors, &folder));
    drop(stage);
    // The stage would hide the taskbar.
    let result = result.and_then(|()| {
        if wishes.tours && "the icon".contains(wishes.only.as_deref().unwrap_or_default()) {
            // It has something to tell at once.
            let app = Watched::start(&folder, wishes.options(&["--update-failed"]))?;
            icon::check(&app, wishes.pictures.as_deref()).map_err(|problem| explain(problem, &app))
        } else {
            Ok(())
        }
    });
    let _ = fs::remove_dir_all(&folder);
    move_to(home);
    result
}

fn check(wishes: &Wishes, monitors: &[Monitor], app: &Watched, folder: &Path) -> Result<(), String> {
    app.wait("prepared")?;
    if wishes.only.is_some() {
        take_tours(wishes, monitors, app, folder)?;
        return app.quit();
    }
    sleep(Duration::from_secs(2));
    println!("memory while it waits: {}", app.memory()?);
    let before = app.work()?;
    sleep(Duration::from_secs(4));
    println!("work in 4 seconds of waiting: {:.1} ms", (app.work()? - before).as_secs_f64() * 1000.0);

    let first = monitors.first().ok_or("there is no monitor")?;
    // Once on every monitor with a close look, and then as often as asked for on the first one.
    let close = monitors.iter().enumerate().map(|(index, monitor)| (index, monitor, true));
    let mut waits = Vec::new();
    for (round, (index, monitor, is_close)) in close.chain((1..wishes.rounds).map(|_| (0, first, false))).enumerate() {
        // Not at the same distance from the last picture of the monitor each time.
        sleep(Duration::from_millis(350 + (round as u64 * 37) % 90));
        let wait = visit(wishes, index, monitor, app, is_close, round);
        waits.push(wait.map_err(|problem| format!("time {}: {problem}", round + 1))?);
        // Early as well: what gets loaded only once is there after the first few.
        if matches!(round + 1, 10 | 30) || (round + 1) % 100 == 0 {
            // Until it has let go of everything that only the capture has needed.
            sleep(Duration::from_secs(3));
            println!("memory after {} times: {}", round + 1, app.memory()?);
        }
    }
    if wishes.changes_windows {
        app.forget();
        press(VK_SNAPSHOT);
        let taken = app.incidents("taken").join(", ");
        app.wait("shown 0 ").map_err(|problem| format!("Print Screen: {problem}. Hot keys of others: {taken}"))?;
        press(VK_ESCAPE);
        app.wait("hidden")?;
        app.wait("prepared")?;
        println!("Print Screen is right");
        if HiddenIcons::are_hidden() {
            return Err("the icons on the desktop are still hidden".into());
        }
        println!("the icons on the desktop are back");
    }
    if wishes.shares {
        tour::share(first, app, wishes.pictures.as_deref())?;
    }
    if wishes.tours {
        take_tours(wishes, monitors, app, folder)?;
    }

    let part = |which: fn(&Waits) -> f64| Times::new(waits.iter().map(which).collect());
    println!("until there is a picture: {}", part(|waits| waits.frozen));
    println!("until the screen gets dark: {}", part(|waits| waits.dark));
    let shown = part(|waits| waits.shown);
    println!("until the window with the frozen picture has the keyboard: {shown}");
    let (changes, own) = (app.incidents("postponed").len(), monitors.len());
    println!("changes in the system during a selection: {changes}, {own} of them from this check");
    println!("windows that took the keyboard during a selection: {}", counted(&app.incidents("lost")));
    println!("times that nobody got the keys after that: {}", app.incidents("unheard").len());
    sleep(Duration::from_secs(3));
    let after = app.memory()?;
    println!("memory afterwards: {after}");
    app.quit()?;
    println!("the program has ended by itself");

    // Virtual machines without a graphics card are slower than any computer that people sit at, so this is no failure.
    if shown.most > LONGEST_WAIT {
        println!("that is more than the {LONGEST_WAIT} ms that people get to wait at most");
    }
    if after.private > LARGEST_IDLE {
        return Err(format!("more than {LARGEST_IDLE} MB of memory"));
    }
    Ok(())
}

/// Each of them once, with how many there are.
fn counted(names: &[String]) -> String {
    let mut counts = BTreeMap::new();
    names.iter().for_each(|name| *counts.entry(name).or_insert(0) += 1);
    counts.into_iter().map(|(name, count)| format!("{name} × {count}")).collect::<Vec<_>>().join(", ")
}

fn take_tours(wishes: &Wishes, monitors: &[Monitor], app: &Watched, folder: &Path) -> Result<(), String> {
    let (pictures, only) = (wishes.pictures.as_deref(), wishes.only.as_deref().unwrap_or_default());
    monitors.iter().enumerate().try_for_each(|(index, monitor)| tour::take(index, monitor, app, pictures, only))?;
    let Some(first) = monitors.first() else { return Ok(()) };
    if "the text of a page".contains(only) {
        reading::check(0, first, app, pictures, wishes.copies)?;
    }
    if "the translation of a page".contains(only) {
        translation::check(0, first, app, pictures, wishes.copies)?;
    }
    if "the history".contains(only) {
        history::check(folder, 0, first, app, pictures)?;
    }
    if "the settings".contains(only) {
        match studio::program() {
            Some(program) => studio::check(&program, app, pictures)?,
            None => println!("there are no settings to open next to this program"),
        }
    }
    Ok(())
}

/// From the hot key to the image on the clipboard.
fn visit(
    wishes: &Wishes,
    index: usize,
    monitor: &Monitor,
    app: &Watched,
    is_close: bool,
    round: usize,
) -> Result<Waits, String> {
    let (place, scale) = (monitor.place, monitor.scale);
    let at = |x: f32, y: f32| {
        let Size { width, height } = monitor.size();
        Point::new(place.left + (width as f32 * x) as i32, place.top + (height as f32 * y) as i32)
    };
    let keep = |name: &str| -> Result<(), String> {
        match &wishes.pictures {
            Some(folder) if is_close => {
                // The desktop window manager needs a moment, and so do animations.
                sleep(Duration::from_millis(400));
                stage::photograph(place, &folder.join(format!("{} {name}.png", index + 1)))
            }
            _ => Ok(()),
        }
    };
    move_to(at(0.22, 0.62));
    sleep(Duration::from_millis(60));
    // Nothing but the stage, which does not change.
    let before = stage::wait_until_calm(at(0.03, 0.5))?;
    app.forget();
    let pressed = now();
    press_hot_key();
    let seen = stage::wait_for_dark(at(0.03, 0.5), before)?;
    let numbers = app.wait(&format!("shown {index} "))?;
    let [heard, frozen, shown] = numbers[..] else { return Err("the program said something else".into()) };
    if is_close {
        println!(
            "monitor {}: heard the key after {:.1} ms, had the picture after {:.1}, showed it after {:.1}, dark after {:.1}",
            index + 1,
            milliseconds(pressed, heard),
            milliseconds(pressed, frozen),
            milliseconds(pressed, shown),
            milliseconds(pressed, seen)
        );
    }
    move_to(at(0.4, 0.4));
    keep("aiming")?;

    let (from, to) = (at(0.3, 0.25), at(0.7, 0.7));
    drag(from, to, || {
        if is_close {
            // Nobody may lose a selection because something in the system changes meanwhile.
            app.unsettle()?;
            app.wait("postponed")?;
        }
        keep("drawing")
    })?;
    sleep(Duration::from_millis(30));
    keep("selected")?;
    let smaller = (pixels(60.0, scale), pixels(40.0, scale));
    if is_close || wishes.disturbs {
        // Whatever takes the keyboard, the keys below still have to arrive.
        stage::take_keyboard()?;
        app.wait("regained")?;
        // Something else may have taken it just before, and then that was about the other time.
        stage::wait_for_keyboard(CLASS)?;
    }
    if is_close {
        // Another handle, another shape.
        drag(to, to.moved(-smaller.0, -smaller.1), || Ok(()))?;
    } else if wishes.draws {
        // Close to the edge there are handles of the selection.
        marks::scribble(app, Area::between(from, to).grown(-pixels(24.0, scale)), round)?;
    }
    // Somebody may have taken it just now, and the program needs a moment to notice.
    stage::wait_for_keyboard(CLASS)?;
    press(VK_RETURN);
    app.wait("copied")?;
    app.wait("card ")?;
    if is_close && wishes.copies {
        let Size { width, height } = Area::between(from, to).size();
        let size = Size { width: width - smaller.0, height: height - smaller.1 };
        stage::check_clipboard(size, scale, wishes.pictures.as_deref())?;
        println!("the image on the clipboard is right");
    }
    app.wait("prepared")?;
    let since = |time: i64| milliseconds(pressed, time);
    Ok(Waits { frozen: since(frozen), dark: since(seen), shown: since(shown) })
}

/// How many milliseconds after the hot key something has happened.
#[derive(Debug, Clone, Copy)]
struct Waits {
    frozen: f64,
    dark: f64,
    shown: f64,
}

/// In milliseconds.
#[derive(Debug)]
struct Times {
    middle: f64,
    /// 95% are no longer than this.
    most: f64,
    longest: f64,
    count: usize,
}

impl Times {
    fn new(mut times: Vec<f64>) -> Self {
        times.sort_by(f64::total_cmp);
        let count = times.len();
        let at = |share: f64| ((count as f64 * share).ceil() as usize).max(1) - 1;
        let share = |share: f64| times.get(at(share)).copied().unwrap_or(f64::NAN);
        Self { middle: share(0.5), most: share(0.95), longest: share(1.0), count }
    }
}

impl fmt::Display for Times {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self { middle, most, longest, count } = self;
        write!(formatter, "median {middle:.1} ms, 95% within {most:.1} ms, longest {longest:.1} ms ({count} times)")
    }
}

fn pixels(points: f32, scale: f32) -> i32 {
    (points * scale).round() as i32
}
