//! What is recorded and how: from an area and the settings to what the other program is asked for.

use std::path::PathBuf;

use screenshot_recording::{
    CameraLook, Codec, LEAST_SIDE, MovieFormat, MovieJob, RecordJob, Recorded, Sound, Source, movie_size,
};
use screenshot_settings::{ImageScale, RecordFormat, Settings, key};

use crate::geometry::{Area, Size};

/// Pictures in a second of a movie that is going to be an animation. More would only cost time.
const ANIMATION_RATE: u32 = 30;
/// What an animation gets at most: pixels across, and pictures in a second.
const ANIMATION: (u32, u32) = (1200, 15);
/// A replay runs all day, and nobody watches it for its beauty.
const REPLAY_RATE: u32 = 30;

/// An area of a monitor, or all of it. Everything is in the pixels of the monitor.
#[derive(Debug, Clone, PartialEq)]
pub struct Target {
    /// What the system calls the monitor.
    pub display: String,
    pub area: Area,
    bounds: Area,
    /// Pixels per point.
    pub scale: f32,
}

/// A movie has an even number of pixels in both directions. One more would have to be squeezed into it, which makes all
/// letters blurry. Very small areas get as large as a movie has to be.
fn fitting(area: Area, bounds: Area) -> Area {
    let side = |length: i32, most: i32| length.max(LEAST_SIDE as i32).min(most) & !1;
    let size = Size { width: side(area.width(), bounds.width()), height: side(area.height(), bounds.height()) };
    Area::new(area.origin(), size).kept_within(bounds)
}

impl Target {
    /// `bounds` is all of the monitor.
    pub fn new(display: String, area: Area, bounds: Area, scale: f32) -> Self {
        let area = if area == bounds { area } else { fitting(area, bounds) };
        Self { display, area, bounds, scale }
    }

    pub fn whole(display: String, bounds: Area, scale: f32) -> Self {
        Self { display, area: bounds, bounds, scale }
    }

    pub fn is_whole(&self) -> bool {
        self.area == self.bounds
    }
}

/// Animations are silent.
pub fn has_sound(format: RecordFormat) -> bool {
    !MovieFormat::from(format).is_animation()
}

/// The sounds that a movie gets, in the order of their tracks.
pub fn sounds(settings: &Settings) -> Vec<Sound> {
    if !has_sound(settings.get(&key::RECORD_FORMAT)) {
        return Vec::new();
    }
    let wanted = [
        (Sound::System, settings.get(&key::RECORDS_SYSTEM_SOUND)),
        (Sound::Microphone, settings.get(&key::RECORDS_MICROPHONE)),
    ];
    wanted.into_iter().filter(|(_, is_wanted)| *is_wanted).map(|(sound, _)| sound).collect()
}

/// `process` is this program, whose sounds do not belong in a movie.
pub fn job(settings: &Settings, target: &Target, process: u32, folder: PathBuf) -> RecordJob {
    job_within(settings, target, process, folder, u32::MAX)
}

/// The same for what is kept all day long.
pub fn replay_job(settings: &Settings, target: &Target, process: u32, folder: PathBuf) -> RecordJob {
    job_within(settings, target, process, folder, REPLAY_RATE)
}

fn job_within(settings: &Settings, target: &Target, process: u32, folder: PathBuf, fastest: u32) -> RecordJob {
    let format = settings.get(&key::RECORD_FORMAT);
    let has_sound = has_sound(format);
    let rate = if has_sound { settings.get(&key::RECORD_RATE) } else { ANIMATION_RATE }.min(fastest);
    let codec = Codec::of(format);
    let is_reduced = !has_sound || settings.get(&key::RECORD_SCALE) == ImageScale::Single;
    let [left, top, across, down] =
        [target.area.left, target.area.top, target.area.width(), target.area.height()].map(|side| side.max(0) as u32);
    let (width, height) = movie_size((across, down), target.scale.into(), rate, codec, is_reduced);
    let has_microphone = has_sound && settings.get(&key::RECORDS_MICROPHONE);
    RecordJob {
        source: Source::Display {
            name: target.display.clone(),
            area: (!target.is_whole()).then_some([left, top, across, down]),
        },
        width,
        height,
        rate,
        codec,
        records_system_sound: has_sound && settings.get(&key::RECORDS_SYSTEM_SOUND),
        microphone: has_microphone.then(|| settings.get(&key::MICROPHONE)),
        shows_pointer: settings.get(&key::RECORDS_POINTER),
        silent_process: process,
        folder,
    }
}

/// What has to happen to a movie before it is what the user wants, or nothing if it is that already.
pub fn conversion(format: RecordFormat, movie: &Recorded) -> Option<MovieJob> {
    if !has_sound(format) {
        let (widest, rate) = ANIMATION;
        let job = MovieJob::new(format.into());
        return Some(MovieJob { width: Some(movie.width.min(widest)), rate: Some(rate), ..job });
    }
    // Most players play only the first of several sounds.
    (movie.sounds.len() > 1).then(|| MovieJob::new(format.into()))
}

/// The window of the camera, if the user wants one. `stage` is where it may be, on the desktop.
pub fn camera(settings: &Settings, stage: Area, scale: f32) -> Option<CameraLook> {
    settings.get(&key::SHOWS_CAMERA).then(|| CameraLook {
        camera: settings.get(&key::CAMERA),
        shape: settings.get(&key::CAMERA_SHAPE),
        size: settings.get(&key::CAMERA_SIZE),
        is_mirrored: settings.get(&key::CAMERA_IS_MIRRORED),
        corner: settings.get(&key::CAMERA_CORNER),
        area: [stage.left, stage.top, stage.width(), stage.height()],
        scale: scale.into(),
    })
}

/// The user has changed the window itself, or has closed it. What makes no sense becomes what the setting allows.
pub fn remember_camera(settings: &mut Settings, look: Option<&CameraLook>) {
    settings.set(&key::SHOWS_CAMERA, look.is_some());
    if let Some(look) = look {
        settings.set(&key::CAMERA, look.camera.clone());
        settings.set(&key::CAMERA_SHAPE, look.shape);
        settings.set(&key::CAMERA_SIZE, look.size);
        settings.set(&key::CAMERA_IS_MIRRORED, look.is_mirrored);
        settings.set(&key::CAMERA_CORNER, look.corner);
    }
}

#[cfg(test)]
mod tests {
    use screenshot_settings::{CameraCorner, CameraShape};

    use super::*;

    const SCREEN: Area = Area { left: 0, top: 0, right: 3840, bottom: 2160 };

    fn target(left: i32, top: i32, right: i32, bottom: i32) -> Target {
        Target::new(r"\\.\DISPLAY1".to_owned(), Area { left, top, right, bottom }, SCREEN, 2.0)
    }

    fn asked(settings: &Settings, target: &Target) -> RecordJob {
        job(settings, target, 7, PathBuf::from("somewhere"))
    }

    fn movie(width: u32, sounds: Vec<Sound>) -> Recorded {
        Recorded { file: "recording.mp4".into(), seconds: 2.0, bytes: 9, width, height: 400, sounds, lost: 0 }
    }

    #[test]
    fn every_pixel_of_an_area_becomes_one_of_the_movie() {
        let job = asked(&Settings::default(), &target(101, 50, 702, 551));
        let area = Some([101, 50, 600, 500]);
        assert_eq!(job.source, Source::Display { name: r"\\.\DISPLAY1".into(), area });
        assert_eq!((job.width, job.height, job.rate, job.codec), (600, 500, 60, Codec::H264));
        assert!(job.records_system_sound && job.shows_pointer && job.microphone.is_none());
        assert_eq!(job.silent_process, 7);
    }

    #[test]
    fn tiny_areas_get_large_enough_and_stay_on_the_screen() {
        assert_eq!(target(3835, 2150, 3838, 2155).area, Area { left: 3808, top: 2128, right: 3840, bottom: 2160 });
        assert_eq!(target(10, 20, 43, 400).area, Area { left: 10, top: 20, right: 42, bottom: 400 });
    }

    #[test]
    fn a_whole_screen_has_no_area() {
        let whole = target(0, 0, 3840, 2160);
        assert!(whole.is_whole() && whole == Target::whole(r"\\.\DISPLAY1".to_owned(), SCREEN, 2.0));
        let job = asked(&Settings::default(), &whole);
        assert!(matches!(job.source, Source::Display { area: None, .. }));
        assert_eq!((job.width, job.height), (3840, 2160));
    }

    #[test]
    fn animations_are_small_and_silent() {
        let mut settings = Settings::default();
        settings.set(&key::RECORD_FORMAT, RecordFormat::Gif);
        settings.set(&key::RECORDS_MICROPHONE, true);
        let job = asked(&settings, &target(0, 0, 1000, 600));
        assert_eq!((job.width, job.height, job.rate), (500, 300, 30));
        assert!(job.sounds().is_empty() && sounds(&settings).is_empty());
        let conversion = conversion(RecordFormat::Gif, &movie(1600, Vec::new())).unwrap();
        assert_eq!((conversion.width, conversion.rate, conversion.format), (Some(1200), Some(15), MovieFormat::Gif));
    }

    #[test]
    fn follows_the_settings() {
        let mut settings = Settings::default();
        settings.set(&key::RECORD_FORMAT, RecordFormat::Hevc);
        settings.set(&key::RECORD_SCALE, ImageScale::Single);
        settings.set(&key::RECORDS_MICROPHONE, true);
        settings.set(&key::MICROPHONE, "desk".to_owned());
        settings.set(&key::RECORDS_POINTER, false);
        let job = asked(&settings, &target(0, 0, 1000, 600));
        assert_eq!((job.width, job.height, job.codec), (500, 300, Codec::Hevc));
        assert_eq!((job.microphone.as_deref(), job.shows_pointer), (Some("desk"), false));
        assert_eq!(job.sounds(), sounds(&settings), "the bar shows the sounds that the movie has");
        let replay = replay_job(&settings, &target(0, 0, 1000, 600), 7, PathBuf::from("somewhere"));
        assert_eq!(replay, RecordJob { rate: 30, ..job });
    }

    #[test]
    fn only_movies_with_two_sounds_have_to_change() {
        assert_eq!(conversion(RecordFormat::Mp4, &movie(600, vec![Sound::System])), None);
        let both = conversion(RecordFormat::Hevc, &movie(600, vec![Sound::System, Sound::Microphone]));
        assert_eq!(both, Some(MovieJob::new(MovieFormat::Hevc)));
    }

    #[test]
    fn the_camera_is_where_the_user_has_left_it() {
        let (mut settings, stage) = (Settings::default(), Area { left: -100, top: 20, right: 500, bottom: 420 });
        assert_eq!(camera(&settings, stage, 1.5), None);
        settings.set(&key::SHOWS_CAMERA, true);
        let look = camera(&settings, stage, 1.5).unwrap();
        assert_eq!((look.area, look.scale, look.corner), ([-100, 20, 600, 400], 1.5, CameraCorner::BottomRight));
        let changed = CameraLook { shape: CameraShape::Square, size: 9000.0, corner: CameraCorner::TopLeft, ..look };
        remember_camera(&mut settings, Some(&changed));
        let known = camera(&settings, stage, 1.5).unwrap();
        assert_eq!((known.shape, known.corner, known.size), (CameraShape::Square, CameraCorner::TopLeft, 480.0));
        remember_camera(&mut settings, None);
        assert_eq!(camera(&settings, stage, 1.5), None);
    }
}
