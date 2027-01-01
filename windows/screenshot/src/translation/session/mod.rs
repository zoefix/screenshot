//! One translation on the screen: the picture, the bar next to it, and the card of a block.

mod blocks;
mod commands;
mod hands;
mod progress;
mod telling;
mod views;

use std::fmt;

use screenshot_reading::Area as Part;
use screenshot_settings::{Settings, TranslationView, key};
use screenshot_translation::name_of;
use windows::Win32::Foundation::HWND;
use windows::core::Result;

use self::hands::Press;
use super::bar::{Bar, Stand, State};
use super::card::BlockCard;
use super::command::Mode;
use super::content::{Content, Words};
use super::keys::KeyRing;
use super::pair::Pair;
use super::places::{Ground, Spot, Target, nearest, place};
use super::plan::{Planner, User};
use super::stage::{Manner, Stage};
use super::work::Translation;
use super::worker::Workbench;
use crate::canvas::Easel;
use crate::floating::Floating;
use crate::geometry::Area;
use crate::history::Details;
use crate::keyboard;
use crate::monitors;

/// The one that it has left when everything fades away.
pub const LEAVE_TIMER: usize = 1;

/// What the program lends to a translation for a moment.
#[derive(Debug)]
pub struct Around<'a> {
    pub easel: &'a Easel,
    pub settings: &'a mut Settings,
}

/// What a translation begins with.
#[derive(Debug)]
pub struct New {
    pub content: Content,
    pub details: Details,
    pub spot: Spot,
    pub manner: Manner,
}

/// What somebody else has to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Deed {
    /// With the picture as it is on the screen.
    Take(Way),
    /// A button says that this has worked.
    CopyText(String),
    /// Nothing does, so somebody else has to.
    CopyAndTell(String),
    /// Those about translations.
    OpenSettings,
    /// This setting has another value.
    Change(&'static str),
    /// For whoever checks this program. Never what a text says.
    Report(&'static str, Vec<i64>),
    Close,
}

/// Where the picture goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    Copy,
    Save,
    Pin,
    Edit,
}

/// While somebody is in the settings, other windows can lie above the translation.
#[derive(Debug, Clone, Copy)]
struct Absence {
    /// Something was missing, and may be there when they come back.
    has_reason: bool,
    /// The keyboard is somewhere else already.
    has_left: bool,
}

pub struct Session {
    work: Translation,
    bench: Workbench,
    content: Content,
    details: Details,
    /// The names of the programs that the picture shows, as far as anybody knows them.
    programs: Vec<String>,
    user: User,
    manner: Manner,
    /// BCP 47: what was asked for last.
    target: String,

    card: Option<BlockCard>,
    bar: Bar,
    stage: Stage,
    mode: Mode,
    /// Somebody likes to see both, but there is nothing to compare yet.
    wants_both: bool,
    /// Alt is held down.
    is_peeking: bool,
    /// Where the picture is when it is alone, on the desktop, and where both are otherwise.
    place: Area,
    pair: Option<Pair>,
    /// The monitor that it is on, and the area with all of them.
    ground: Ground,
    bounds: Area,
    /// It is the picture of a whole monitor, and lies on all of it.
    covers_all: bool,

    targets: Vec<Target>,
    /// The blocks under the pointer, and where Tab was last.
    pointed: Option<u32>,
    focused: Option<u32>,
    /// The keyboard was used last, so what it has reached is marked.
    is_walking: bool,
    press: Option<Press>,
    /// The system tells when the pointer leaves.
    is_tracked: bool,

    /// What the history has already.
    kept_edition: Option<u32>,
    /// Somebody is in the settings, and has to see them.
    absence: Option<Absence>,
    /// The seconds are counted at the moment, and so many have gone by since the program has said something.
    is_counting: bool,
    silence: u32,
    deeds: Vec<Deed>,
}

impl fmt::Debug for Session {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Session").field("work", &self.work).field("place", &self.place).finish_non_exhaustive()
    }
}

/// The monitors, and the area with all of them.
fn survey() -> (Vec<Ground>, Area) {
    let ground = |monitor: &monitors::Monitor| Ground {
        all: monitor.place,
        free: monitor.work.moved(monitor.place.left, monitor.place.top),
        scale: monitor.scale,
    };
    let grounds: Vec<Ground> = monitors::all().iter().map(ground).collect();
    let bounds = grounds.iter().map(|ground| ground.all).reduce(|one, other| Area {
        left: one.left.min(other.left),
        top: one.top.min(other.top),
        right: one.right.max(other.right),
        bottom: one.bottom.max(other.bottom),
    });
    (grounds, bounds.unwrap_or_default())
}

fn sides(Area { left, top, right, bottom }: Area) -> Vec<i64> {
    vec![left.into(), top.into(), right.into(), bottom.into()]
}

impl Session {
    /// Puts the picture on the screen and has it translated. None without a monitor. `cover` is the window that covers the
    /// screen right now, if there is one. Nothing comes between that and the user.
    pub fn open(
        around: &mut Around<'_>,
        new: New,
        user: User,
        bench: Workbench,
        cover: Option<HWND>,
    ) -> Result<Option<Self>> {
        let New { content, details, spot, manner } = new;
        let (grounds, bounds) = survey();
        let Some(place) = place(spot, content.size(), content.scale(), &grounds, monitors::pointer()) else {
            return Ok(None);
        };
        let Some(ground) = nearest(&grounds, place.middle()).map(|index| grounds[index]) else { return Ok(None) };
        let covers_all = ground.all.shared_with(place) == Some(ground.all);
        let stage = Stage::new(around.easel, &content, place, (ground, bounds), covers_all, manner)?;
        let work = Translation::new(content.size());
        let target = Planner { settings: around.settings, user: &user, keys: &KeyRing }.target();
        let state = State {
            mode: Mode::Translation,
            status: work.status(),
            source: None,
            target: name_of(&target),
            has_picture: false,
            has_text: false,
        };
        let stand = Stand {
            around: place,
            limits: if covers_all { ground.all } else { ground.free },
            scale: ground.scale,
            accent: manner.accent,
            is_secret: manner.is_secret,
            is_calm: manner.is_calm,
        };
        let bar = Bar::new(around.easel, stage.layers(), state, stand)?;
        let mut session = Self {
            work,
            bench,
            programs: details.shown(),
            content,
            details,
            user,
            manner,
            target,
            card: None,
            bar,
            stage,
            mode: Mode::Translation,
            wants_both: around.settings.get(&key::TRANSLATE_VIEW) == TranslationView::Both,
            is_peeking: false,
            place,
            pair: None,
            ground,
            bounds,
            covers_all,
            targets: Vec::new(),
            pointed: None,
            focused: None,
            is_walking: false,
            press: None,
            is_tracked: false,
            kept_edition: None,
            absence: None,
            is_counting: false,
            silence: 0,
            deeds: vec![Deed::Report("translation", sides(place))],
        };
        session.begin(around, cover)?;
        Ok(Some(session))
    }

    fn begin(&mut self, around: &mut Around<'_>, cover: Option<HWND>) -> Result<()> {
        self.stage.show(cover);
        if cover.is_none() {
            self.stage.take_keyboard();
        }
        self.stage.set_reading(around.easel, true)?;
        self.bar.appear(around.easel, cover)?;
        let place = self.bar.place();
        self.report("translation-bar", sides(place));
        // Last, because it takes a moment to start a program.
        self.start(around)
    }

    /// Everything stops, and nobody can press anything any more. What is left fades away until its `LEAVE_TIMER` rings.
    pub fn close(mut self, easel: &Easel) -> Result<Floating> {
        self.work.close(&mut self.bench);
        self.bench.end();
        let Self { stage, bar, card, .. } = self;
        // Whichever of both has the keyboard.
        let windows = [Some(stage.window()), card.as_ref().map(BlockCard::window)];
        windows.into_iter().flatten().for_each(keyboard::give_back);
        // Their windows go at once. What could be seen of the bar belongs to the stage.
        drop((card, bar));
        stage.leave(easel, LEAVE_TIMER)
    }

    /// The one that gets the keyboard.
    pub fn window(&self) -> HWND {
        self.stage.window()
    }

    /// Somebody goes to it without a mouse: to the card, if there is one.
    pub fn take_keyboard(&self) {
        match &self.card {
            Some(card) => card.take_keyboard(),
            None => self.come_forward(),
        }
    }

    pub fn owns(&self, window: HWND) -> bool {
        self.stage.owns(window)
            || self.bar.window() == window
            || self.card.as_ref().is_some_and(|card| card.owns(window))
    }

    pub fn take_deeds(&mut self) -> Vec<Deed> {
        std::mem::take(&mut self.deeds)
    }

    fn report(&mut self, word: &'static str, numbers: Vec<i64>) {
        self.deeds.push(Deed::Report(word, numbers));
    }

    // MARK: What is taken along

    /// Where the picture is, or would be if it was alone.
    pub fn place(&self) -> Area {
        self.place
    }

    pub fn details(&self) -> &Details {
        &self.details
    }

    /// The picture, and the words that belong into it. Any thread can put them together.
    pub fn parts(&self) -> (Content, Vec<Words>) {
        (self.content.clone(), self.work.all_shown())
    }

    /// Whether the history does not have this picture yet. It gets each of them once.
    pub fn take_is_new(&mut self) -> bool {
        let edition = Some(self.work.edition());
        std::mem::replace(&mut self.kept_edition, edition) != edition
    }

    /// Where a part of the picture is in the translation, on the desktop.
    fn on_desktop(&self, part: Part) -> Area {
        self.stage.area_of(part, &self.content)
    }
}
