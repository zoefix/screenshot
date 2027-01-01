//! What is on the bar: before a recording, while it runs, and while its movie is on the way. The tools for drawing are
//! on another one.

use screenshot_model::MarkTool;
use screenshot_recording::Sound;
use screenshot_settings::{RecordFormat, Settings, ShownKeys, key};

use crate::recording::drawing::{COLORS, TOOLS};
use crate::recording::plan::has_sound;

/// Something that can be pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    SystemSound,
    Microphone,
    Camera,
    Pointer,
    Clicks,
    Keys,
    Draw,
    /// The format, and in its menu everything else that there is to choose.
    Format,
    Close,
    Start,
    /// Ends the countdown.
    Wait,
    Pause,
    /// To begin again, or to throw everything away.
    More,
    Stop,
    Tool(MarkTool),
    Color(u32),
    TakeBack,
    Clear,
    Fading,
    EndDrawing,
}

impl Button {
    /// What most people want next. It has the other color, and a word on it.
    pub fn is_large(self) -> bool {
        matches!(self, Self::Start | Self::Wait | Self::Stop)
    }

    /// Whether there is a menu, with an arrow or without one.
    pub fn has_menu(self) -> bool {
        matches!(self, Self::Microphone | Self::Camera | Self::Keys | Self::Format | Self::More)
    }

    /// Whether a click opens the menu, because there is nothing else to do.
    pub fn is_menu(self) -> bool {
        matches!(self, Self::Format | Self::More)
    }
}

/// A button as it is right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Knob {
    pub button: Button,
    /// Instead of a picture.
    pub word: Option<&'static str>,
    pub is_on: bool,
    pub is_usable: bool,
    /// The right part of it opens the menu.
    pub has_arrow: bool,
}

/// What the light next to the time does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Light {
    Bright,
    Dim,
    /// Nothing is recorded at the moment.
    Off,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    Knob(Knob),
    Divider,
    /// How loud the microphone is.
    Wave,
    Clock {
        light: Light,
        time: String,
        size: String,
    },
    /// It takes a moment.
    Finishing,
}

/// Things that belong together are on one piece of glass.
pub type Groups = Vec<Vec<Item>>;

fn knob(button: Button, is_on: bool) -> Knob {
    Knob { button, word: None, is_on, is_usable: true, has_arrow: false }
}

fn plain(button: Button) -> Item {
    Item::Knob(knob(button, false))
}

/// The same in all languages.
pub fn name_of(format: RecordFormat) -> &'static str {
    match format {
        RecordFormat::Mp4 => "MP4",
        RecordFormat::Hevc => "HEVC",
        RecordFormat::Gif => "GIF",
        RecordFormat::Webp => "WebP",
        RecordFormat::Apng => "APNG",
    }
}

/// Before the recording. While the seconds go by, there is only the way back.
pub fn offer(settings: &Settings, is_drawing: bool, is_counting: bool) -> Groups {
    let format = settings.get(&key::RECORD_FORMAT);
    let has_sound = has_sound(format);
    let has_microphone = settings.get(&key::RECORDS_MICROPHONE);
    let item = |button: Button, is_on: bool, makes_sense: bool| {
        let has_arrow = button.has_menu() && !button.is_menu();
        let word = (button == Button::Format).then(|| name_of(format));
        Item::Knob(Knob { button, word, is_on, is_usable: makes_sense && !is_counting, has_arrow })
    };
    let mut contents = vec![
        item(Button::SystemSound, settings.get(&key::RECORDS_SYSTEM_SOUND), has_sound),
        item(Button::Microphone, has_microphone, has_sound),
    ];
    contents.extend((has_microphone && has_sound).then_some(Item::Wave));
    contents.extend([
        item(Button::Camera, settings.get(&key::SHOWS_CAMERA), true),
        item(Button::Pointer, settings.get(&key::RECORDS_POINTER), true),
        item(Button::Clicks, settings.get(&key::SHOWS_CLICKS), true),
        item(Button::Keys, settings.get(&key::SHOWN_KEYS) != ShownKeys::Off, true),
        Item::Divider,
        item(Button::Draw, is_drawing, true),
    ]);
    let others = vec![item(Button::Format, false, true), Item::Divider, item(Button::Close, false, true)];
    vec![contents, others, vec![plain(if is_counting { Button::Wait } else { Button::Start })]]
}

/// What is known about the movie while it is recorded.
#[derive(Debug, Clone, Copy)]
pub struct Course<'a> {
    pub seconds: f64,
    pub bytes: u64,
    pub is_paused: bool,
    /// Those that the movie has, and those of them that are silent at the moment.
    pub sounds: &'a [Sound],
    pub muted: &'a [Sound],
    pub is_drawing: bool,
    /// Nothing blinks for people who do not want that.
    pub is_calm: bool,
}

/// While it is recorded. A sound can only become silent then: its track is there from the beginning.
pub fn controls(settings: &Settings, course: Course<'_>) -> Groups {
    let light = if course.is_paused {
        Light::Off
    } else if course.is_calm || (course.seconds as u64).is_multiple_of(2) {
        Light::Bright
    } else {
        Light::Dim
    };
    let clock = Item::Clock {
        light,
        time: crate::recording::figures::time(course.seconds),
        size: crate::recording::figures::size(course.bytes),
    };
    let item = |button: Button, is_on: bool| Item::Knob(knob(button, is_on));
    let mut contents = Vec::new();
    for (sound, button) in [(Sound::System, Button::SystemSound), (Sound::Microphone, Button::Microphone)] {
        if course.sounds.contains(&sound) {
            let is_heard = !course.muted.contains(&sound);
            contents.push(item(button, is_heard));
            contents.extend((sound == Sound::Microphone && is_heard).then_some(Item::Wave));
        }
    }
    contents.extend([
        item(Button::Camera, settings.get(&key::SHOWS_CAMERA)),
        item(Button::Clicks, settings.get(&key::SHOWS_CLICKS)),
        item(Button::Keys, settings.get(&key::SHOWN_KEYS) != ShownKeys::Off),
        item(Button::Draw, course.is_drawing),
    ]);
    // One that is on shows the sign for going on.
    let others = vec![item(Button::Pause, course.is_paused), plain(Button::More)];
    vec![vec![clock], contents, others, vec![plain(Button::Stop)]]
}

/// There is nothing left to do.
pub fn finishing() -> Groups {
    vec![vec![Item::Finishing]]
}

/// How far somebody has come with drawing.
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub tool: Option<MarkTool>,
    pub color: u32,
    pub can_take_back: bool,
    pub has_marks: bool,
    pub is_fading: bool,
}

/// A few tools, a few colors, and nothing to adjust.
pub fn tools(palette: Palette) -> Groups {
    let item = |button: Button, is_on: bool, is_usable: bool| Item::Knob(Knob { is_usable, ..knob(button, is_on) });
    let mut items: Vec<Item> =
        TOOLS.iter().map(|&tool| item(Button::Tool(tool), palette.tool == Some(tool), true)).collect();
    items.push(Item::Divider);
    items.extend(COLORS.iter().map(|&(_, color)| item(Button::Color(color), palette.color == color, true)));
    items.extend([
        Item::Divider,
        item(Button::TakeBack, false, palette.can_take_back),
        item(Button::Clear, false, palette.has_marks),
        item(Button::Fading, palette.is_fading, true),
        Item::Divider,
        plain(Button::EndDrawing),
    ]);
    vec![items]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn knobs(groups: &[Vec<Item>]) -> Vec<Knob> {
        let knob = |item: &Item| if let Item::Knob(knob) = item { Some(*knob) } else { None };
        groups.iter().flatten().filter_map(knob).collect()
    }

    fn find(groups: &[Vec<Item>], button: Button) -> Option<Knob> {
        knobs(groups).into_iter().find(|knob| knob.button == button)
    }

    fn course<'a>(sounds: &'a [Sound], muted: &'a [Sound]) -> Course<'a> {
        let (seconds, bytes) = (225.0, 19_293_798);
        Course { seconds, bytes, is_paused: false, sounds, muted, is_drawing: false, is_calm: false }
    }

    #[test]
    fn offers_what_the_settings_say() {
        let mut settings = Settings::default();
        let groups = offer(&settings, false, false);
        let on: Vec<Button> = knobs(&groups).iter().filter(|knob| knob.is_on).map(|knob| knob.button).collect();
        assert_eq!(on, [Button::SystemSound, Button::Pointer]);
        assert!(!groups.iter().flatten().any(|item| *item == Item::Wave), "there is nothing to hear");
        settings.set(&key::RECORDS_MICROPHONE, true);
        assert_eq!(offer(&settings, false, false)[0][2], Item::Wave, "right next to the microphone");
        let arrows: Vec<Button> = knobs(&groups).iter().filter(|knob| knob.has_arrow).map(|knob| knob.button).collect();
        assert_eq!(arrows, [Button::Microphone, Button::Camera, Button::Keys]);
    }

    #[test]
    fn animations_have_nothing_to_hear() {
        let mut settings = Settings::default();
        settings.set(&key::RECORD_FORMAT, RecordFormat::Gif);
        settings.set(&key::RECORDS_MICROPHONE, true);
        let groups = offer(&settings, false, false);
        for button in [Button::SystemSound, Button::Microphone] {
            assert!(!find(&groups, button).unwrap().is_usable);
        }
        assert!(find(&groups, Button::Camera).unwrap().is_usable);
        assert_eq!(find(&groups, Button::Format).unwrap().word, Some("GIF"));
        assert!(!groups.iter().flatten().any(|item| *item == Item::Wave));
    }

    #[test]
    fn while_it_counts_there_is_only_the_way_back() {
        let groups = offer(&Settings::default(), false, true);
        let usable: Vec<Button> = knobs(&groups).iter().filter(|knob| knob.is_usable).map(|knob| knob.button).collect();
        assert_eq!(usable, [Button::Wait]);
        assert!(find(&groups, Button::Start).is_none());
    }

    #[test]
    fn controls_only_what_the_movie_has() {
        let settings = Settings::default();
        let silent = controls(&settings, course(&[], &[]));
        assert!(find(&silent, Button::SystemSound).is_none() && find(&silent, Button::Microphone).is_none());
        let both = [Sound::System, Sound::Microphone];
        let groups = controls(&settings, course(&both, &[Sound::System]));
        assert!(!find(&groups, Button::SystemSound).unwrap().is_on && find(&groups, Button::Microphone).unwrap().is_on);
        assert!(groups[1].contains(&Item::Wave));
        let muted = controls(&settings, course(&both, &both));
        assert!(!muted[1].contains(&Item::Wave), "nobody hears that");
        assert_eq!(knobs(&groups).last().unwrap().button, Button::Stop);
    }

    #[test]
    fn the_light_tells_whether_anything_is_recorded() {
        let light = |course: Course<'_>| match &controls(&Settings::default(), course)[0][0] {
            Item::Clock { light, time, size } => (*light, time.clone(), size.clone()),
            item => panic!("{item:?} instead of a clock"),
        };
        let now = course(&[], &[]);
        assert_eq!(light(now), (Light::Dim, "03:45".to_owned(), "18.4 MB".to_owned()));
        assert_eq!(light(Course { seconds: 226.0, ..now }).0, Light::Bright);
        assert_eq!(light(Course { is_calm: true, ..now }).0, Light::Bright);
        assert_eq!(light(Course { is_paused: true, ..now }).0, Light::Off);
    }

    #[test]
    fn drawing_has_few_tools() {
        let palette = Palette {
            tool: Some(MarkTool::Arrow),
            color: 0xFF_453A,
            can_take_back: false,
            has_marks: true,
            is_fading: false,
        };
        let groups = tools(palette);
        let on: Vec<Button> = knobs(&groups).iter().filter(|knob| knob.is_on).map(|knob| knob.button).collect();
        assert_eq!(on, [Button::Tool(MarkTool::Arrow), Button::Color(0xFF_453A)]);
        assert!(!find(&groups, Button::TakeBack).unwrap().is_usable && find(&groups, Button::Clear).unwrap().is_usable);
    }
}
