//! What can be chosen. The names in the file are the same on all systems.

use serde::{Deserialize, Serialize};

/// Names a list of choices with the text of each. The first one is what the app comes with.
macro_rules! choices {
    ($($(#[$note:meta])* $name:ident { $first:ident = $first_text:literal $(, $case:ident = $text:literal)* $(,)? })*) => {$(
        $(#[$note])*
        #[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
        pub enum $name {
            #[default]
            #[serde(rename = $first_text)]
            $first,
            $(#[serde(rename = $text)] $case,)*
        }

        impl $name {
            pub const ALL: &[Self] = &[Self::$first $(, Self::$case)*];

            pub fn text(self) -> &'static str {
                match self {
                    Self::$first => $first_text,
                    $(Self::$case => $text,)*
                }
            }
        }
    )*};
}

choices! {
    Language { System = "system", TraditionalChinese = "zh-Hant", SimplifiedChinese = "zh-Hans", English = "en", Japanese = "ja" }

    OutputStyle { Transparent = "transparent", Backdrop = "backdrop", Plain = "plain" }

    ShadowChoice { System = "system", Soft = "soft", None = "none" }

    /// `Picture` is one of the user's own, and `Solid` a single color.
    BackdropChoice {
        Dawn = "dawn", Dusk = "dusk", Mist = "mist", Graphite = "graphite", Paper = "paper", Wallpaper = "wallpaper",
        Picture = "picture", Solid = "solid",
    }

    /// The shape of a finished image on a backdrop, width to height.
    OutputRatio {
        Free = "free", Square = "1:1", FourThree = "4:3", ThreeTwo = "3:2", Wide = "16:9", Portrait = "4:5", Tall = "9:16",
    }

    ImageFormat { Png = "png", Jpeg = "jpeg", Heic = "heic", Avif = "avif", Webp = "webp", Tiff = "tiff", Pdf = "pdf" }

    /// `Native` has as many pixels as the screen, `Single` one for each point.
    ImageScale { Native = "native", Single = "single" }

    ColorFormat { Hex = "hex", Rgb = "rgb", Oklch = "oklch" }

    /// Who translates what is on a picture. `System` asks nobody, and only turns one way of writing Chinese into the other.
    TranslationEngine { System = "system", Cloud = "cloud", Local = "local", Assistant = "assistant" }

    /// How a translation begins to be shown: in place of the original, or next to it.
    TranslationView { Translation = "translation", Both = "both" }

    ThumbnailSide { Right = "right", Left = "left" }

    /// `Mp4` is H.264, which plays everywhere.
    RecordFormat { Mp4 = "mp4", Hevc = "hevc", Gif = "gif", Webp = "webp", Apng = "apng" }

    CameraShape { Circle = "circle", Square = "square" }

    /// Where the window of the camera rests in the recorded area.
    CameraCorner {
        BottomRight = "bottomRight", BottomLeft = "bottomLeft", TopLeft = "topLeft", TopRight = "topRight",
    }

    /// Which of the keys that are pressed a recording shows. `Shortcuts` are those with Ctrl, Alt or the Windows key and the
    /// function keys, but nothing that is typed.
    ShownKeys { Off = "off", Shortcuts = "shortcuts", All = "all" }
}

impl OutputRatio {
    /// Width divided by height.
    pub fn value(self) -> Option<f64> {
        Some(match self {
            Self::Free => return None,
            Self::Square => 1.0,
            Self::FourThree => 4.0 / 3.0,
            Self::ThreeTwo => 3.0 / 2.0,
            Self::Wide => 16.0 / 9.0,
            Self::Portrait => 4.0 / 5.0,
            Self::Tall => 9.0 / 16.0,
        })
    }
}

impl ImageFormat {
    pub fn extension(self) -> &'static str {
        if self == Self::Jpeg { "jpg" } else { self.text() }
    }

    pub fn has_quality(self) -> bool {
        matches!(self, Self::Jpeg | Self::Heic | Self::Avif | Self::Webp)
    }

    pub fn has_transparency(self) -> bool {
        self != Self::Jpeg
    }
}
