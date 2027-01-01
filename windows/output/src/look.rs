//! How a finished image looks. The rules and the numbers are those of the app for macOS (`OutputLook.swift`).

use screenshot_image::{self as drawing, ColorStop, Look};
use screenshot_settings::{BackdropChoice, ShadowChoice};
use serde::{Deserialize, Serialize};

/// The corners of a system window on a Mac, as a continuous curve.
pub const SYSTEM_RADIUS: f64 = 16.0;

/// Takes the place of a picture that cannot be read.
const MISSING: u32 = 0x3A_3D46;

/// Nothing gets longer than this for its ratio. With two pixels for each point it is as much as WebP can hold.
const LONGEST_SIDE: f64 = 8191.0;

/// Lengths are points. The one that changes nothing has zeros everywhere.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct OutputLook {
    pub corner_radius: f64,
    pub shadow: Option<Shadow>,
    pub backdrop: Option<Backdrop>,
    /// At least. How much it is around a certain image depends on the ratio.
    pub padding: Padding,
    /// Width divided by height of the finished image, or nothing for whatever comes of it.
    pub ratio: Option<f64>,
    /// A line of text below the image.
    pub watermark: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Shadow {
    pub sigma: f64,
    pub offset_y: f64,
    pub opacity: f64,
}

impl Shadow {
    /// Measured from the shadow of a system window (spec/UI.md 3).
    pub const SYSTEM: Self = Self { sigma: 20.0, offset_y: 18.0, opacity: 0.715 };
    pub const SOFT: Self = Self { sigma: 14.0, offset_y: 8.0, opacity: 0.3 };

    pub fn chosen(choice: ShadowChoice) -> Option<Self> {
        match choice {
            ShadowChoice::System => Some(Self::SYSTEM),
            ShadowChoice::Soft => Some(Self::SOFT),
            ShadowChoice::None => None,
        }
    }

    /// How far it reaches to the left and to the right before it is invisible.
    pub fn reach(self) -> f64 {
        self.sigma * 2.8
    }

    /// The same shadow, larger or smaller as a whole, so that it reaches this far and nothing cuts it off. A smaller
    /// one is lighter as well, or it would look like a border. None when nothing is left.
    pub fn reaching(self, distance: f64) -> Option<Self> {
        if distance <= 0.0 || self.reach() <= 0.0 {
            return None;
        }
        let factor = distance / self.reach();
        Some(Self {
            sigma: self.sigma * factor,
            offset_y: self.offset_y * factor,
            opacity: self.opacity * (1.0 + factor.min(1.0)) / 2.0,
        })
    }
}

/// What lies behind an image.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Backdrop {
    /// One color or a gradient. The angle is in degrees clockwise, and 0 runs from left to right.
    Colors { stops: Vec<Stop>, angle: f64 },
    /// It comes from a file, which may be gone.
    Picture,
}

/// A color as 0xRRGGBB, at a position from 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Stop {
    pub position: f64,
    pub color: u32,
}

impl Backdrop {
    /// `color` is `#RRGGBB`, for the choice of a single one.
    pub fn chosen(choice: BackdropChoice, color: &str) -> Self {
        let blend = |colors: [u32; 3]| {
            let stops = [0.0, 0.52, 1.0].into_iter().zip(colors);
            Self::Colors { stops: stops.map(|(position, color)| Stop { position, color }).collect(), angle: 40.0 }
        };
        match choice {
            BackdropChoice::Dawn => blend([0x8C_A8FA, 0xC7_A8F5, 0xFF_C2B3]),
            BackdropChoice::Dusk => blend([0x2B_2B5F, 0x6C_468E, 0xE3_7A6C]),
            BackdropChoice::Mist => blend([0xCD_E6EC, 0xBA_D5EA, 0xDC_E1F5]),
            BackdropChoice::Graphite => blend([0x2B_2D34, 0x3A_3D46, 0x4B_4F5A]),
            BackdropChoice::Paper => blend([0xFA_F8F4, 0xF4_F1EB, 0xEC_E8E0]),
            BackdropChoice::Wallpaper | BackdropChoice::Picture => Self::Picture,
            BackdropChoice::Solid => {
                let color = parse_color(color).unwrap_or(0xE8_ECF4);
                Self::Colors { stops: vec![Stop { position: 0.0, color }], angle: 0.0 }
            }
        }
    }
}

/// `#RRGGBB`, or the same without the first character.
fn parse_color(text: &str) -> Option<u32> {
    let digits = text.strip_prefix('#').unwrap_or(text);
    let is_color = digits.len() == 6 && digits.bytes().all(|digit| digit.is_ascii_hexdigit());
    is_color.then(|| u32::from_str_radix(digits, 16).ok()).flatten()
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Padding {
    pub top: f64,
    pub left: f64,
    pub bottom: f64,
    pub right: f64,
}

impl Padding {
    pub fn all(length: f64) -> Self {
        Self { top: length, left: length, bottom: length, right: length }
    }

    /// Just enough room for a shadow.
    pub fn around(shadow: Shadow) -> Self {
        let reach = shadow.reach();
        Self { top: (reach - shadow.offset_y).max(0.0), left: reach, bottom: reach + shadow.offset_y, right: reach }
    }

    /// With as much more on two opposite sides as the finished image needs for its ratio, in whole pixels and on both
    /// sides the same, so that the image stays in the middle. `content` is its size in points. An image that is so long
    /// that no format could hold the result keeps its own shape.
    pub fn grown(self, ratio: Option<f64>, content: (f64, f64), scale: f64) -> Self {
        let Some(ratio) = ratio.filter(|ratio| ratio.is_finite() && *ratio > 0.0 && scale > 0.0) else { return self };
        let pixels = |points: f64| (points * scale).round();
        let width = pixels(self.left) + pixels(content.0) + pixels(self.right);
        let height = pixels(self.top) + pixels(content.1) + pixels(self.bottom);
        let across = ((height * ratio - width).max(0.0) / 2.0).round();
        let down = ((width / ratio - height).max(0.0) / 2.0).round();
        if (width + 2.0 * across).max(height + 2.0 * down) > LONGEST_SIDE * scale {
            return self;
        }
        Self {
            top: (pixels(self.top) + down) / scale,
            left: (pixels(self.left) + across) / scale,
            bottom: (pixels(self.bottom) + down) / scale,
            right: (pixels(self.right) + across) / scale,
        }
    }
}

impl OutputLook {
    /// The colors behind an image, as the core reads them. A picture has the color that takes its place until somebody
    /// has loaded it.
    pub fn stops(&self) -> Vec<ColorStop> {
        let stop = |position: f64, color: u32| {
            let [_, red, green, blue] = color.to_be_bytes();
            ColorStop { position, red, green, blue, alpha: 255 }
        };
        match &self.backdrop {
            None => Vec::new(),
            Some(Backdrop::Colors { stops, .. }) => stops.iter().map(|next| stop(next.position, next.color)).collect(),
            Some(Backdrop::Picture) => vec![stop(0.0, MISSING)],
        }
    }

    /// What the core has to draw around an image of this size in pixels. A picture behind it and the line of text come
    /// later. `stops` are those from above.
    pub fn around<'a>(&self, stops: &'a [ColorStop], size: (usize, usize), scale: f64, is_shaped: bool) -> Look<'a> {
        let content = (size.0 as f64 / scale, size.1 as f64 / scale);
        let Padding { top, left, bottom, right } = self.padding.grown(self.ratio, content, scale);
        let shadow =
            self.shadow.map(|Shadow { sigma, offset_y, opacity }| drawing::Shadow { sigma, offset_y, opacity });
        let angle = if let Some(Backdrop::Colors { angle, .. }) = &self.backdrop { *angle } else { 0.0 };
        Look {
            scale,
            // The corners of a window are in its pixels already. This is for its shadow.
            corner_radius: if is_shaped { SYSTEM_RADIUS } else { self.radius_for(content) },
            content_is_shaped: is_shaped,
            shadow: shadow.unwrap_or_default(),
            padding: drawing::Padding { top, left, bottom, right },
            backdrop: match stops {
                [] => drawing::Backdrop::None,
                _ => drawing::Backdrop::Colors { stops, angle },
            },
            stamp: None,
        }
    }

    /// Small images get smaller corners, or they would turn into pills.
    pub fn radius_for(&self, content: (f64, f64)) -> f64 {
        self.corner_radius.min(content.0.min(content.1) * 0.13)
    }
}

/// The same with the same numbers as `OutputLookTests.swift`.
#[cfg(test)]
mod tests {
    use screenshot_settings::OutputRatio;

    use super::*;

    fn padded(points: f64, ratio: Option<f64>) -> OutputLook {
        OutputLook { padding: Padding::all(points), ratio, ..OutputLook::default() }
    }

    /// What the core makes of an image of so many pixels.
    fn canvas(look: &OutputLook, size: (usize, usize), scale: f64) -> (usize, usize) {
        let canvas = look.around(&look.stops(), size, scale, false).canvas(size.0, size.1).unwrap();
        (canvas.width, canvas.height)
    }

    #[test]
    fn the_finished_image_has_the_ratio() {
        let images = [
            ((960, 540), 2.0),
            ((540, 960), 2.0),
            ((1, 1), 1.0),
            ((333, 4001), 2.0),
            ((2879, 101), 1.5),
            ((5120, 2880), 2.0),
            ((77, 50), 0.31),
        ];
        for &ratio in OutputRatio::ALL {
            for (size, scale) in images {
                let before = canvas(&padded(56.0, None), size, scale);
                let after = canvas(&padded(56.0, ratio.value()), size, scale);
                assert!(after.0 >= before.0 && after.1 >= before.1, "nothing is cut off");
                assert!(after.0 == before.0 || after.1 == before.1, "it grows in one direction only");
                let Some(value) = ratio.value() else {
                    assert_eq!(after, before);
                    continue;
                };
                let (wide, high) = (after.0 as f64, after.1 as f64);
                let off = (wide - high * value).abs().min((high - wide / value).abs());
                assert!(off <= 1.0, "{size:?} became {after:?} for {}", ratio.text());
            }
        }
    }

    #[test]
    fn the_image_stays_in_the_middle() {
        let padding = Padding::all(56.0);
        let wide = padding.grown(Some(1.0), (480.0, 271.0), 2.0);
        let high = padding.grown(Some(1.0), (271.0, 480.0), 2.0);
        assert!(wide.left == 56.0 && wide.right == 56.0 && wide.top == wide.bottom && wide.top > 56.0);
        assert!(high.top == 56.0 && high.bottom == 56.0 && high.left == high.right && high.left > 56.0);
    }

    /// Otherwise a preview would show something else than the file.
    #[test]
    fn a_very_long_image_keeps_its_shape_at_any_scale() {
        let (padding, ratio) = (Padding::all(56.0), Some(16.0 / 9.0));
        for scale in [0.05, 0.4, 1.0, 2.0, 3.0] {
            assert_eq!(padding.grown(ratio, (1200.0, 9000.0), scale), padding, "{scale}");
            assert_ne!(padding.grown(ratio, (1200.0, 4000.0), scale), padding, "{scale}");
        }
    }

    #[test]
    fn nonsense_is_no_ratio() {
        let padding = Padding::all(10.0);
        for ratio in [f64::NAN, f64::INFINITY, 0.0, -1.0] {
            assert_eq!(padding.grown(Some(ratio), (100.0, 100.0), 1.0), padding);
        }
    }

    #[test]
    fn a_shadow_fills_its_room() {
        for own in [Shadow::SYSTEM, Shadow::SOFT] {
            for room in [1.0, 13.0, 28.0, 56.0] {
                let cast = own.reaching(room).unwrap();
                let padding = Padding::around(cast);
                assert!((cast.reach() - room).abs() < 1e-9 && padding.left == padding.right);
                assert!((padding.left - room).abs() < 1e-9 && padding.top > 0.0);
                assert!((cast.offset_y / cast.sigma - own.offset_y / own.sigma).abs() < 1e-9, "it keeps its shape");
                if cast.reach() < own.reach() - 1e-9 {
                    assert!(cast.opacity < own.opacity && cast.opacity > own.opacity / 2.0);
                } else {
                    assert_eq!(cast.opacity, own.opacity);
                }
                assert!((padding.bottom - padding.top - 2.0 * cast.offset_y).abs() < 1e-9);
            }
        }
        assert_eq!(Shadow::SYSTEM.reaching(0.0), None);
    }

    #[test]
    fn a_picture_has_a_color_until_it_is_loaded() {
        for choice in [BackdropChoice::Picture, BackdropChoice::Wallpaper] {
            let look = OutputLook { backdrop: Some(Backdrop::chosen(choice, "")), ..OutputLook::default() };
            let stop = ColorStop { position: 0.0, red: 0x3A, green: 0x3D, blue: 0x46, alpha: 255 };
            assert_eq!(look.stops(), [stop]);
        }
    }

    #[test]
    fn a_window_keeps_its_own_corners() {
        let look = OutputLook { corner_radius: 30.0, ..padded(10.0, None) };
        assert_eq!(look.around(&[], (900, 900), 2.0, false).corner_radius, 30.0);
        let shaped = look.around(&[], (900, 900), 2.0, true);
        assert!(shaped.corner_radius == SYSTEM_RADIUS && shaped.content_is_shaped);
    }

    #[test]
    fn small_images_have_small_corners() {
        let look = OutputLook { corner_radius: 16.0, ..OutputLook::default() };
        // 100 by 60 points.
        assert_eq!(look.around(&[], (200, 120), 2.0, false).corner_radius, 60.0 * 0.13);
        assert_eq!(look.around(&[], (600, 400), 2.0, false).corner_radius, 16.0);
    }

    #[test]
    fn colors_are_read_as_the_user_writes_them() {
        for (text, color) in [("#123456", 0x12_3456), ("abCDef", 0xAB_CDEF), ("red", 0xE8_ECF4), ("+12345", 0xE8_ECF4)]
        {
            let expected = Backdrop::Colors { stops: vec![Stop { position: 0.0, color }], angle: 0.0 };
            assert_eq!(Backdrop::chosen(BackdropChoice::Solid, text), expected, "{text}");
        }
        let Backdrop::Colors { stops, angle } = Backdrop::chosen(BackdropChoice::Dawn, "") else { unreachable!() };
        assert_eq!((stops.len(), angle, stops[1]), (3, 40.0, Stop { position: 0.52, color: 0xC7_A8F5 }));
    }
}
