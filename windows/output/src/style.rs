//! What the settings say about the look of an image.

use std::path::PathBuf;

use screenshot_settings::{BackdropChoice, ImageScale, OutputStyle, Settings, key};

use crate::look::{Backdrop, OutputLook, Padding, SYSTEM_RADIUS, Shadow};
use crate::{Surroundings, backdrops, watermark};

/// How an image is meant to look. Read from the settings once, so that a change halfway through cannot mix two looks.
#[derive(Debug, Clone, PartialEq)]
pub struct Style {
    pub(crate) look: OutputLook,
    /// One pixel per point instead of all that the screen has.
    pub(crate) is_reduced: bool,
    /// The file with the picture behind the image.
    pub(crate) picture: Option<PathBuf>,
}

/// What makes an image stand out from the screen that it lies on. Lengths are points.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Edge {
    pub corner_radius: f64,
    pub shadow: Shadow,
}

impl Style {
    /// For a look that somebody else has put together, such as the one around a movie. `picture` is the file behind it.
    pub fn with(look: OutputLook, picture: Option<PathBuf>) -> Self {
        let picture = picture.filter(|_| look.backdrop == Some(Backdrop::Picture));
        Self { look, is_reduced: false, picture }
    }

    /// The style of the settings, or the one that the user has picked for a single image.
    pub fn new(settings: &Settings, surroundings: &Surroundings, picked: Option<OutputStyle>) -> Self {
        let look = look(settings, picked.unwrap_or_else(|| settings.get(&key::STYLE)));
        let picture = match settings.get(&key::BACKDROP) {
            BackdropChoice::Wallpaper => surroundings.wallpaper.clone(),
            _ => backdrops::file(&surroundings.backdrops, &settings.get(&key::BACKDROP_PICTURE)),
        };
        let picture = picture.filter(|_| look.backdrop == Some(Backdrop::Picture));
        Self { look, is_reduced: settings.get(&key::SCALE) == ImageScale::Single, picture }
    }

    pub fn look(&self) -> &OutputLook {
        &self.look
    }

    /// The file with the picture behind the image.
    pub fn picture(&self) -> Option<&PathBuf> {
        self.picture.as_ref()
    }

    /// The corners and the shadow for an image of this size in points that lies on the screen by itself. Without a
    /// shadow nobody could tell it from everything around it, so it always has one.
    pub fn edge(&self, size: (f64, f64), is_shaped: bool) -> Edge {
        let corner_radius = if is_shaped { SYSTEM_RADIUS } else { self.look.radius_for(size) };
        Edge { corner_radius, shadow: self.look.shadow.unwrap_or(Shadow::SOFT) }
    }
}

fn look(settings: &Settings, style: OutputStyle) -> OutputLook {
    let shadow = Shadow::chosen(settings.get(&key::SHADOW));
    let follows_system = settings.get(&key::FOLLOW_SYSTEM_CORNERS);
    let corner_radius = if follows_system { SYSTEM_RADIUS } else { settings.get(&key::CORNER_RADIUS) };
    match style {
        OutputStyle::Plain => OutputLook::default(),
        OutputStyle::Transparent => {
            let shadow = shadow.and_then(|shadow| shadow.reaching(settings.get(&key::SHADOW_ROOM)));
            let padding = shadow.map(Padding::around).unwrap_or_default();
            OutputLook { corner_radius, shadow, padding, ..OutputLook::default() }
        }
        OutputStyle::Backdrop => OutputLook {
            corner_radius,
            shadow,
            backdrop: Some(Backdrop::chosen(settings.get(&key::BACKDROP), &settings.get(&key::BACKDROP_COLOR))),
            padding: Padding::all(settings.get(&key::BACKDROP_PADDING)),
            ratio: settings.get(&key::RATIO).value(),
            watermark: watermark::cleaned(&settings.get(&key::WATERMARK)),
        },
    }
}

/// The same with the same numbers as `OutputLookTests.swift`.
#[cfg(test)]
mod tests {
    use std::path::Path;

    use screenshot_settings::{OutputRatio, ShadowChoice};
    use serde_json::json;

    use super::*;

    /// The numbers in spec/UI.md 3.
    #[test]
    fn at_first_the_shadow_has_half_the_room_of_a_system_window() {
        let mut settings = Settings::default();
        let transparent = look(&settings, OutputStyle::Transparent);
        assert_eq!(transparent.shadow, Some(Shadow { sigma: 10.0, offset_y: 9.0, opacity: 0.715 * 0.75 }));
        assert_eq!(transparent.padding, Padding { top: 19.0, left: 28.0, bottom: 37.0, right: 28.0 });
        assert_eq!(transparent.corner_radius, 16.0);
        settings.set(&key::SHADOW_ROOM, 56.0);
        let system = look(&settings, OutputStyle::Transparent);
        assert_eq!(system.shadow, Some(Shadow::SYSTEM));
        assert_eq!(system.padding, Padding { top: 38.0, left: 56.0, bottom: 74.0, right: 56.0 });
    }

    #[test]
    fn without_room_there_is_no_shadow_and_without_a_shadow_no_room() {
        let mut settings = Settings::default();
        settings.set(&key::SHADOW_ROOM, 0.0);
        let tight = look(&settings, OutputStyle::Transparent);
        assert_eq!(tight, OutputLook { corner_radius: SYSTEM_RADIUS, ..OutputLook::default() });
        settings.set(&key::SHADOW_ROOM, 56.0);
        settings.set(&key::SHADOW, ShadowChoice::None);
        assert_eq!(look(&settings, OutputStyle::Transparent), tight);
    }

    #[test]
    fn there_is_a_limit_to_the_room() {
        let mut settings = Settings::default();
        for (stored, room) in [(-5, 0.0), (900, 56.0)] {
            settings.change("style.shadowRoom", Some(&json!(stored))).unwrap();
            assert_eq!(look(&settings, OutputStyle::Transparent).padding.left, room);
        }
    }

    #[test]
    fn the_room_belongs_to_transparent_images() {
        let mut settings = Settings::default();
        let before = look(&settings, OutputStyle::Backdrop);
        settings.set(&key::SHADOW_ROOM, 5.0);
        assert_eq!(look(&settings, OutputStyle::Backdrop), before);
        assert_eq!((before.shadow, before.padding), (Some(Shadow::SYSTEM), Padding::all(56.0)));
        assert_eq!(look(&settings, OutputStyle::Plain), OutputLook::default());
    }

    #[test]
    fn ratio_and_watermark_belong_to_the_backdrop() {
        let mut settings = Settings::default();
        settings.set(&key::RATIO, OutputRatio::Square);
        settings.set(&key::WATERMARK, "  Aurora \n".to_owned());
        for style in [OutputStyle::Transparent, OutputStyle::Plain] {
            let look = look(&settings, style);
            assert_eq!((look.ratio, look.watermark, look.backdrop), (None, None, None));
        }
        let look = look(&settings, OutputStyle::Backdrop);
        assert_eq!((look.ratio, look.watermark.as_deref()), (Some(1.0), Some("Aurora")));
        assert!(look.backdrop.is_some());
    }

    #[test]
    fn corners_follow_the_system_or_the_user() {
        let mut settings = Settings::default();
        settings.set(&key::CORNER_RADIUS, 24.0);
        assert_eq!(look(&settings, OutputStyle::Transparent).corner_radius, 16.0);
        settings.set(&key::FOLLOW_SYSTEM_CORNERS, false);
        assert_eq!(look(&settings, OutputStyle::Transparent).corner_radius, 24.0);
    }

    #[test]
    fn knows_which_picture_is_behind_the_image() {
        let id = "0B1D4B0E-6C5A-4E0B-9E55-3A1F2C7D8E90";
        let surroundings = Surroundings {
            backdrops: PathBuf::from("backdrops"),
            wallpaper: Some(PathBuf::from("wallpaper.jpg")),
            ..Surroundings::default()
        };
        let mut settings = Settings::default();
        settings.set(&key::BACKDROP_PICTURE, id.to_owned());
        let picture = |settings: &Settings, picked| Style::new(settings, &surroundings, Some(picked)).picture;
        assert_eq!(picture(&settings, OutputStyle::Backdrop), None, "dawn needs none");
        settings.set(&key::BACKDROP, BackdropChoice::Picture);
        let own = Path::new("backdrops").join(format!("{id}.jpg"));
        assert_eq!(picture(&settings, OutputStyle::Backdrop), Some(own));
        assert_eq!(picture(&settings, OutputStyle::Transparent), None);
        settings.set(&key::BACKDROP, BackdropChoice::Wallpaper);
        assert_eq!(picture(&settings, OutputStyle::Backdrop), surroundings.wallpaper);
        // Without a name there is the color that takes its place.
        settings.set(&key::BACKDROP, BackdropChoice::Picture);
        settings.set(&key::BACKDROP_PICTURE, "../secret".to_owned());
        let style = Style::new(&settings, &surroundings, Some(OutputStyle::Backdrop));
        assert_eq!((style.picture, style.look.backdrop), (None, Some(Backdrop::Picture)));
    }

    #[test]
    fn an_image_on_the_screen_always_has_a_shadow() {
        let mut settings = Settings::default();
        let edge = |settings: &Settings, picked, size, is_shaped| {
            Style::new(settings, &Surroundings::default(), Some(picked)).edge(size, is_shaped)
        };
        let large = (800.0, 600.0);
        let usual = edge(&settings, OutputStyle::Transparent, large, false);
        assert_eq!(usual, Edge { corner_radius: 16.0, shadow: Shadow::SYSTEM.reaching(28.0).unwrap() });
        assert_eq!(edge(&settings, OutputStyle::Transparent, (100.0, 50.0), false).corner_radius, 6.5);
        let plain = edge(&settings, OutputStyle::Plain, large, false);
        assert_eq!(plain, Edge { corner_radius: 0.0, shadow: Shadow::SOFT });
        assert_eq!(edge(&settings, OutputStyle::Plain, large, true).corner_radius, SYSTEM_RADIUS);
        settings.set(&key::SHADOW, ShadowChoice::None);
        assert_eq!(edge(&settings, OutputStyle::Backdrop, large, false).shadow, Shadow::SOFT);
    }

    #[test]
    fn what_the_user_has_picked_comes_first() {
        let mut settings = Settings::default();
        settings.set(&key::SCALE, ImageScale::Single);
        let surroundings = Surroundings::default();
        assert_eq!(Style::new(&settings, &surroundings, None).look, look(&settings, OutputStyle::Transparent));
        let plain = Style::new(&settings, &surroundings, Some(OutputStyle::Plain));
        assert!(plain.look == OutputLook::default() && plain.is_reduced);
    }
}
