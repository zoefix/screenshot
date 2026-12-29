/// How to write down a color.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ColorNotation {
    /// `#RRGGBB`
    Hex,
    /// `rgb(r, g, b)`
    Rgb,
    /// `oklch(L% C H)`
    Oklch,
}

impl ColorNotation {
    /// Writes an sRGB color.
    pub fn format(self, red: u8, green: u8, blue: u8) -> String {
        match self {
            Self::Hex => format!("#{red:02X}{green:02X}{blue:02X}"),
            Self::Rgb => format!("rgb({red}, {green}, {blue})"),
            Self::Oklch => oklch([red, green, blue]),
        }
    }
}

/// Through Oklab with the matrices of CSS Color 4.
fn oklch(color: [u8; 3]) -> String {
    let [red, green, blue] = color.map(linear);
    let long = (0.4122214708 * red + 0.5363325363 * green + 0.0514459929 * blue).cbrt();
    let medium = (0.2119034982 * red + 0.6806995451 * green + 0.1073969566 * blue).cbrt();
    let short = (0.0883024619 * red + 0.2817188376 * green + 0.6299787005 * blue).cbrt();
    let lightness = 0.2104542553 * long + 0.7936177850 * medium - 0.0040720468 * short;
    let a = 1.9779984951 * long - 2.4285922050 * medium + 0.4505937099 * short;
    let b = 0.0259040371 * long + 0.7827717662 * medium - 0.8086757660 * short;

    let percent = lightness * 100.0;
    let chroma = a.hypot(b);
    // The hue of a grey is nothing but rounding errors.
    if chroma < 0.0005 {
        return format!("oklch({percent:.1}% 0.000 0)");
    }
    let hue = b.atan2(a).to_degrees().rem_euclid(360.0);
    // Would be written as 360.0.
    let hue = if hue >= 359.95 { 0.0 } else { hue };
    format!("oklch({percent:.1}% {chroma:.3} {hue:.1})")
}

/// Undoes the transfer curve of sRGB.
fn linear(channel: u8) -> f64 {
    let value = f64::from(channel) / 255.0;
    if value <= 0.04045 { value / 12.92 } else { ((value + 0.055) / 1.055).powf(2.4) }
}

#[cfg(test)]
mod tests {
    use super::ColorNotation::{Hex, Oklch, Rgb};

    #[test]
    fn writes_hex_and_rgb() {
        assert_eq!(Hex.format(0, 10, 255), "#000AFF");
        assert_eq!(Rgb.format(0, 10, 255), "rgb(0, 10, 255)");
    }

    #[test]
    fn writes_oklch_like_css() {
        assert_eq!(Oklch.format(255, 0, 0), "oklch(62.8% 0.258 29.2)");
        assert_eq!(Oklch.format(0, 255, 0), "oklch(86.6% 0.295 142.5)");
        assert_eq!(Oklch.format(0, 0, 255), "oklch(45.2% 0.313 264.1)");
        assert_eq!(Oklch.format(102, 51, 153), "oklch(44.0% 0.160 303.4)");
    }

    #[test]
    fn greys_have_no_hue() {
        assert_eq!(Oklch.format(255, 255, 255), "oklch(100.0% 0.000 0)");
        assert_eq!(Oklch.format(128, 128, 128), "oklch(60.0% 0.000 0)");
        assert_eq!(Oklch.format(0, 0, 0), "oklch(0.0% 0.000 0)");
    }
}
