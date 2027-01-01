//! A line of text in the font of the system.

use std::ptr::null;

use screenshot_output::encoder::{Extent, Line, Picture};
use windows::Win32::Foundation::{E_OUTOFMEMORY, E_UNEXPECTED};
use windows::Win32::Globalization::GetUserDefaultLocaleName;
use windows::Win32::Graphics::Direct2D::Common::{D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT};
use windows::Win32::Graphics::Direct2D::{
    D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_RENDER_TARGET_PROPERTIES,
    D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, D2D1CreateFactory, ID2D1Factory,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_MEDIUM,
    DWRITE_LINE_METRICS, DWRITE_TEXT_METRICS, DWRITE_TRIMMING, DWRITE_TRIMMING_GRANULARITY_CHARACTER,
    DWRITE_WORD_WRAPPING_NO_WRAP, DWriteCreateFactory, IDWriteFactory, IDWriteTextLayout,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Imaging::{GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad};
use windows::core::{BOOL, Error, PCWSTR, Result, w};
use windows_numerics::{Matrix3x2, Vector2};

use crate::system::imaging;

/// Longer than any line, in points.
const ENDLESS: f64 = 100_000.0;

/// `LOCALE_NAME_MAX_LENGTH`
const LONGEST_LOCALE: usize = 85;

/// A line as it is going to be drawn.
struct Set {
    layout: IDWriteTextLayout,
    extent: Extent,
}

/// The font of Windows 11, or that of the systems before it.
fn family(writing: &IDWriteFactory) -> PCWSTR {
    let (new, old) = (w!("Segoe UI Variable Text"), w!("Segoe UI"));
    let (mut fonts, mut index, mut exists) = (None, 0, BOOL(0));
    // SAFETY: All places are valid during the calls.
    let result = unsafe {
        writing
            .GetSystemFontCollection(&mut fonts, false)
            .and_then(|()| fonts.map_or(Ok(()), |fonts| fonts.FindFamilyName(new, &mut index, &mut exists)))
    };
    if result.is_ok() && exists.as_bool() { new } else { old }
}

/// Some Chinese characters look different in each country.
fn locale() -> [u16; LONGEST_LOCALE] {
    let mut name = [0; LONGEST_LOCALE];
    // SAFETY: The system knows how long the place for the name is. Without a name it stays empty, which is one as well.
    unsafe { GetUserDefaultLocaleName(&mut name) };
    name
}

/// None when there is not even room for the dots.
fn set(line: &Line<'_>) -> Result<Option<Set>> {
    let (room, tall) = (line.room.min(ENDLESS), line.size * 4.0);
    if room <= 0.0 {
        return Ok(None);
    }
    let (units, locale): (Vec<u16>, _) = (line.text.encode_utf16().collect(), locale());
    let (mut whole, mut lines, mut count) = (DWRITE_TEXT_METRICS::default(), [DWRITE_LINE_METRICS::default()], 0);
    // SAFETY: Everything that a call points to lives until it returns.
    let (layout, dots, reach) = unsafe {
        let writing: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let format = writing.CreateTextFormat(
            family(&writing),
            None,
            DWRITE_FONT_WEIGHT_MEDIUM,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            line.size as f32,
            PCWSTR(locale.as_ptr()),
        )?;
        format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
        let dots = writing.CreateEllipsisTrimmingSign(&format)?;
        let trimming = DWRITE_TRIMMING { granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER, ..Default::default() };
        format.SetTrimming(&trimming, &dots)?;
        let layout = writing.CreateTextLayout(&units, &format, room as f32, tall as f32)?;
        layout.GetMetrics(&mut whole)?;
        layout.GetLineMetrics(Some(&mut lines), &mut count)?;
        let reach = layout.GetOverhangMetrics()?;
        (layout, dots.GetMetrics()?, reach)
    };
    let [own] = lines;
    if own.isTrimmed.as_bool() && f64::from(dots.width) > room {
        return Ok(None);
    }
    // The letters are measured from the edges of the room, and outwards.
    let baseline = f64::from(own.baseline);
    let extent = Extent {
        width: f64::from(whole.widthIncludingTrailingWhitespace).min(room),
        ascent: baseline,
        descent: f64::from(own.height) - baseline,
        left: -f64::from(reach.left),
        right: room + f64::from(reach.right),
        above: baseline + f64::from(reach.top),
        below: tall + f64::from(reach.bottom) - baseline,
    };
    Ok(Some(Set { layout, extent }))
}

pub fn measure(line: &Line<'_>) -> Result<Option<Extent>> {
    Ok(set(line)?.map(|set| set.extent))
}

/// The letters on nothing. The processor draws them, so they look the same whatever graphics card there is.
pub fn draw(
    line: &Line<'_>,
    scale: f64,
    (width, height): (u32, u32),
    start: (f64, f64),
    is_white: bool,
) -> Result<Picture> {
    let Set { layout, extent } = set(line)?.ok_or_else(|| Error::from(E_UNEXPECTED))?;
    let mut picture = Picture::empty(width, height).ok_or_else(|| Error::from(E_OUTOFMEMORY))?;
    let properties = D2D1_RENDER_TARGET_PROPERTIES {
        pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_B8G8R8A8_UNORM, alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED },
        dpiX: 96.0,
        dpiY: 96.0,
        ..Default::default()
    };
    let shade = if is_white { 1.0 } else { 0.0 };
    let scale = scale as f32;
    let from_points =
        Matrix3x2 { m11: scale, m12: 0.0, m21: 0.0, m22: scale, m31: start.0 as f32, m32: start.1 as f32 };
    // SAFETY: Everything belongs to the same factory, and the picture has room for all rows.
    unsafe {
        let sheet = imaging()?.CreateBitmap(width, height, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad)?;
        let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
        let target = factory.CreateWicBitmapRenderTarget(&sheet, &properties)?;
        let ink = target.CreateSolidColorBrush(&D2D1_COLOR_F { r: shade, g: shade, b: shade, a: 1.0 }, None)?;
        target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
        target.BeginDraw();
        target.Clear(Some(&D2D1_COLOR_F::default()));
        target.SetTransform(&from_points);
        let origin = Vector2 { x: 0.0, y: -extent.ascent as f32 };
        target.DrawTextLayout(origin, &layout, &ink, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT);
        target.EndDraw(None, None)?;
        sheet.CopyPixels(null(), width * 4, picture.pixels_mut())?;
    }
    Ok(picture)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(text: &str, room: f64) -> Line<'_> {
        Line { text, size: 13.0, room }
    }

    fn extent(text: &str, room: f64) -> Extent {
        measure(&line(text, room)).unwrap().unwrap()
    }

    #[test]
    fn letters_have_the_size_of_the_font() {
        windows::core::init_mta().unwrap();
        let word = extent("Aurora", f64::INFINITY);
        assert!((30.0..60.0).contains(&word.width), "{word:?}");
        assert!((11.0..17.0).contains(&word.ascent) && (2.0..6.0).contains(&word.descent), "{word:?}");
        // No letter of this word goes below the line, and the first one is a capital.
        assert!((8.0..11.0).contains(&word.above) && word.below.abs() < 1.0, "{word:?}");
        assert!(word.left.abs() < 3.0 && (word.right - word.width).abs() < 3.0, "{word:?}");
        assert!(extent("Aurora Aurora", f64::INFINITY).width > 2.0 * word.width);
        assert!(extent("gjpqy", f64::INFINITY).below > 2.0);
    }

    #[test]
    fn a_line_ends_where_its_room_ends() {
        windows::core::init_mta().unwrap();
        let text = "浮水印 © 2026 ".repeat(8);
        let (whole, short) = (extent(&text, f64::INFINITY), extent(&text, 100.0));
        assert!(whole.width > 300.0 && (50.0..=100.0).contains(&short.width), "{whole:?} and {short:?}");
        assert!(short.right < 105.0, "{short:?}");
        assert_eq!(measure(&line(&text, 2.0)).unwrap(), None);
        assert_eq!(measure(&line(&text, -5.0)).unwrap(), None);
    }

    #[test]
    fn letters_are_white_or_black_on_nothing() {
        windows::core::init_mta().unwrap();
        for is_white in [true, false] {
            let picture = draw(&line("Aurora", f64::INFINITY), 2.0, (100, 40), (4.0, 28.0), is_white).unwrap();
            let pixels = picture.pixels().as_chunks::<4>().0;
            assert_eq!(pixels.iter().map(|pixel| pixel[3]).max(), Some(255), "strokes are wider than a pixel");
            let shade = |alpha: u8| if is_white { alpha } else { 0 };
            assert!(pixels.iter().all(|&[blue, green, red, alpha]| [blue, green, red] == [shade(alpha); 3]));
            // They stand on their line, and nothing is above them.
            let rows: Vec<usize> =
                (0..40).filter(|y| pixels[y * 100..][..100].iter().any(|pixel| pixel[3] > 0)).collect();
            assert!((6..14).contains(&rows[0]) && (27..=29).contains(&rows[rows.len() - 1]), "{rows:?}");
        }
    }

    #[test]
    fn any_writing_can_be_set() {
        windows::core::init_mta().unwrap();
        for text in ["नमस्ते", "مرحبا", "👍🏽 Aurora", "日本語", "e\u{301}"] {
            let extent = extent(text, 200.0);
            assert!(extent.width > 0.0 && extent.width <= 200.0, "{text}: {extent:?}");
            let size = ((extent.width * 2.0) as u32 + 40, 80);
            assert!(draw(&line(text, 200.0), 2.0, size, (20.0, 50.0), true).is_ok(), "{text}");
        }
    }
}
