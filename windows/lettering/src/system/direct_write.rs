//! Letters with DirectWrite, drawn by Direct2D on the processor: this process is small, lives only for a moment, and
//! also runs where there is no graphics card.

use std::fmt;
use std::ptr::null;
use std::sync::OnceLock;

use screenshot_image::Pixel;
use windows::Win32::Foundation::E_OUTOFMEMORY;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_ANTIALIAS_MODE_ALIASED, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, D2D1_FACTORY_TYPE_SINGLE_THREADED,
    D2D1_RENDER_TARGET_PROPERTIES, D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE, D2D1CreateFactory, ID2D1Factory,
    ID2D1RenderTarget,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_CLUSTER_METRICS, DWRITE_FACTORY_TYPE_SHARED, DWRITE_FLOW_DIRECTION_RIGHT_TO_LEFT,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT, DWRITE_LINE_SPACING_METHOD_UNIFORM,
    DWRITE_READING_DIRECTION_RIGHT_TO_LEFT, DWRITE_READING_DIRECTION_TOP_TO_BOTTOM, DWRITE_TEXT_METRICS,
    DWRITE_TEXT_RANGE, DWRITE_WORD_WRAPPING_NO_WRAP, DWriteCreateFactory, IDWriteFactory, IDWriteFontCollection,
    IDWriteTextLayout, IDWriteTextLayout1,
};
use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM;
use windows::Win32::Graphics::Imaging::{
    CLSID_WICImagingFactory, GUID_WICPixelFormat32bppPBGRA, IWICImagingFactory, WICBitmapCacheOnLoad,
};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
use windows::core::{BOOL, Error, HSTRING, Interface, PCWSTR, Result, w};
use windows_numerics::{Matrix3x2, Vector2};

use super::signs;
use crate::fonts::{Cluster, Family, Font, Fonts, Piece, Strip};
use crate::frame::Frame;
use crate::languages::is_leftward;

/// Longer than any text, in points. A line only ends where this crate lets it end.
const ENDLESS: f32 = 1.0e6;
/// Compared with the size of the font: how much room each line has, and how far below the top of that its letters
/// stand. It is the same whatever fonts a line needs, so nobody has to ask where they stand.
const ROOM: f32 = 2.0;
const STAND: f32 = 1.5;
/// From this size on, in points, letters are those for headings.
const HEADING: f64 = 20.0;
/// No language has a longer tag.
const LONGEST_TAG: usize = 40;

/// The fonts of Windows. What they need is made when something is written for the first time.
#[derive(Default)]
pub struct SystemFonts {
    tools: OnceLock<Option<Tools>>,
}

impl fmt::Debug for SystemFonts {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("SystemFonts").finish_non_exhaustive()
    }
}

/// Any thread may use these.
struct Tools {
    writing: IDWriteFactory,
    /// The fonts that came with Windows 11. Systems before it have others in their place.
    has_new_interface: bool,
    has_new_code: bool,
}

/// A text in a single line, in a box that is as long as the text and only a little more.
struct Laid {
    layout: IDWriteTextLayout,
    /// Of the box.
    width: f32,
    height: f32,
    /// Where in the box the line begins, and what its letters stand on.
    start: (f32, f32),
    /// Of the text.
    length: f32,
}

/// The name under which the fallback of the system knows a language. Chinese characters have another form in each
/// country.
fn locale(language: &str) -> &str {
    match language {
        "zh-Hant" => "zh-TW",
        "zh-Hans" | "zh" => "zh-CN",
        "ja" => "ja-JP",
        "ko" => "ko-KR",
        other if other.len() <= LONGEST_TAG => other,
        _ => "",
    }
}

fn has(fonts: Option<&IDWriteFontCollection>, name: PCWSTR) -> bool {
    let (mut index, mut exists) = (0, BOOL(0));
    // SAFETY: Both places are valid during the call.
    let result = fonts.map(|fonts| unsafe { fonts.FindFamilyName(name, &mut index, &mut exists) });
    result.is_some_and(|result| result.is_ok()) && exists.as_bool()
}

impl Tools {
    fn new() -> Result<Self> {
        // Direct2D draws on a bitmap that is made with COM, on whatever thread somebody wants to have something drawn.
        windows::core::init_mta()?;
        let mut fonts = None;
        // SAFETY: The place for the fonts is valid during the call.
        let writing: IDWriteFactory = unsafe {
            let writing: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            // Without this there are the old fonts, which every system has.
            let _ = writing.GetSystemFontCollection(&mut fonts, false);
            writing
        };
        Ok(Self {
            writing,
            has_new_interface: has(fonts.as_ref(), w!("Segoe UI Variable Text")),
            has_new_code: has(fonts.as_ref(), w!("Cascadia Mono")),
        })
    }

    /// Characters that it does not have come from the fonts that the system has for the language.
    fn family(&self, font: &Font) -> PCWSTR {
        match font.family {
            Family::Code if self.has_new_code => w!("Cascadia Mono"),
            Family::Code => w!("Consolas"),
            Family::Interface if self.has_new_interface && font.size >= HEADING => w!("Segoe UI Variable Display"),
            Family::Interface if self.has_new_interface => w!("Segoe UI Variable Text"),
            Family::Interface | Family::Former => w!("Segoe UI"),
        }
    }

    /// A text that goes on without an end, unless there is one in it.
    fn layout(&self, text: &str, language: &str, font: &Font) -> Result<IDWriteTextLayout> {
        let (units, locale): (Vec<u16>, _) = (text.encode_utf16().collect(), HSTRING::from(locale(language)));
        let (size, weight) = (font.size as f32, DWRITE_FONT_WEIGHT(font.weight.round() as i32));
        let (style, stretch) = (DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL);
        // SAFETY: Everything that a call points to lives until it returns.
        unsafe {
            let format =
                self.writing.CreateTextFormat(self.family(font), None, weight, style, stretch, size, &locale)?;
            format.SetLineSpacing(DWRITE_LINE_SPACING_METHOD_UNIFORM, ROOM * size, STAND * size)?;
            if font.is_vertical {
                format.SetReadingDirection(DWRITE_READING_DIRECTION_TOP_TO_BOTTOM)?;
                format.SetFlowDirection(DWRITE_FLOW_DIRECTION_RIGHT_TO_LEFT)?;
            } else if is_leftward(language) {
                format.SetReadingDirection(DWRITE_READING_DIRECTION_RIGHT_TO_LEFT)?;
            }
            let (width, height) = if font.is_vertical { (ROOM * size, ENDLESS) } else { (ENDLESS, ROOM * size) };
            let layout = self.writing.CreateTextLayout(&units, &format, width, height)?;
            let seams = font.seams(text, language);
            if !seams.is_empty() {
                let spacing: IDWriteTextLayout1 = layout.cast()?;
                let unit = |byte: usize| text[..byte].encode_utf16().count() as u32;
                for seam in seams {
                    let (start, end) = (unit(seam.start), unit(seam.end));
                    let range = DWRITE_TEXT_RANGE { startPosition: start, length: end - start };
                    spacing.SetCharacterSpacing(0.0, font.air() as f32, 0.0, range)?;
                }
            }
            Ok(layout)
        }
    }

    fn lay_out(&self, text: &str, language: &str, font: &Font) -> Result<Laid> {
        let layout = self.layout(text, language, font)?;
        let (size, mut metrics) = (font.size as f32, DWRITE_TEXT_METRICS::default());
        // SAFETY: Only fills in the numbers.
        unsafe {
            layout.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            layout.GetMetrics(&mut metrics)?;
            // So far away from the corner numbers are not exact any more, so the box gets as small as it can be.
            if font.is_vertical {
                let height = metrics.height.ceil() + 1.0;
                layout.SetMaxHeight(height)?;
                let start = ((ROOM - STAND) * size, 0.0);
                return Ok(Laid { layout, width: ROOM * size, height, start, length: metrics.height });
            }
            let width = metrics.widthIncludingTrailingWhitespace.ceil() + 1.0;
            layout.SetMaxWidth(width)?;
            layout.GetMetrics(&mut metrics)?;
            let start = (metrics.left, STAND * size);
            Ok(Laid { layout, width, height: ROOM * size, start, length: metrics.width })
        }
    }

    fn clusters(&self, text: &str, language: &str, font: &Font) -> Result<Vec<Cluster>> {
        if text.is_empty() {
            return Ok(Vec::new());
        }
        let layout = self.layout(text, language, font)?;
        // There cannot be more of them than units.
        let mut metrics = vec![DWRITE_CLUSTER_METRICS::default(); text.encode_utf16().count()];
        let mut count = 0;
        // SAFETY: Only fills in the numbers.
        unsafe { layout.GetClusterMetrics(Some(&mut metrics), &mut count)? };
        metrics.truncate(count as usize);

        let (mut letters, mut end) = (text.chars(), 0);
        let cluster = |metrics: &DWRITE_CLUSTER_METRICS| {
            let mut units = usize::from(metrics.length);
            while units > 0
                && let Some(letter) = letters.next()
            {
                units = units.saturating_sub(letter.len_utf16());
                end += letter.len_utf8();
            }
            let has = |bit: u16| (metrics._bitfield >> bit) & 1 == 1;
            let width = f64::from(metrics.width);
            Cluster { end, width, is_space: has(1), ends_line: has(2), may_end: has(0) }
        };
        let mut clusters: Vec<Cluster> = metrics.iter().map(cluster).collect();
        if let Some(last) = clusters.last_mut() {
            last.end = text.len();
        }
        Ok(clusters)
    }

    fn strip(&self, text: &str, language: &str, font: &Font) -> Result<Strip> {
        if text.is_empty() {
            return Ok(Strip::default());
        }
        let Laid { layout, width, height, start: (x, y), length } = self.lay_out(text, language, font)?;
        // SAFETY: Only asks.
        let reach = unsafe { layout.GetOverhangMetrics()? };
        // It is measured from the edges of the box, and outwards.
        let ink = Frame {
            left: f64::from(-reach.left - x),
            top: f64::from(-reach.top - y),
            right: f64::from(width + reach.right - x),
            bottom: f64::from(height + reach.bottom - y),
        };
        let is_there = text.chars().any(|letter| !letter.is_whitespace()) && ink.width() > 0.0 && ink.height() > 0.0;
        Ok(Strip { width: length.into(), ink: is_there.then_some(ink) })
    }

    fn draw(&self, (width, height): (u32, u32), language: &str, pieces: &[Piece<'_>]) -> Result<Vec<Pixel>> {
        let mut pixels: Vec<Pixel> = Vec::new();
        let count = width as usize * height as usize;
        pixels.try_reserve_exact(count).map_err(|_| Error::from(E_OUTOFMEMORY))?;
        pixels.resize(count, [0; 4]);
        let properties = D2D1_RENDER_TARGET_PROPERTIES {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            ..Default::default()
        };
        // SAFETY: Everything is made for this sheet and stays on this thread, and there is room for all of its rows.
        unsafe {
            let imaging: IWICImagingFactory = CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let sheet = imaging.CreateBitmap(width, height, &GUID_WICPixelFormat32bppPBGRA, WICBitmapCacheOnLoad)?;
            let factory: ID2D1Factory = D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None)?;
            let target = factory.CreateWicBitmapRenderTarget(&sheet, &properties)?;
            target.SetTextAntialiasMode(D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE);
            target.BeginDraw();
            target.Clear(Some(&D2D1_COLOR_F::default()));
            let result = pieces.iter().try_for_each(|piece| self.write(&target, language, piece));
            target.EndDraw(None, None)?;
            result?;
            sheet.CopyPixels(null(), width * 4, pixels.as_flattened_mut())?;
        }
        Ok(pixels)
    }

    fn write(&self, target: &ID2D1RenderTarget, language: &str, piece: &Piece<'_>) -> Result<()> {
        let [_, r, g, b] = piece.color.to_be_bytes().map(|channel| f32::from(channel) / 255.0);
        let clip = D2D_RECT_F {
            left: piece.clip.left as f32,
            top: piece.clip.top as f32,
            right: piece.clip.right as f32,
            bottom: piece.clip.bottom as f32,
        };
        // SAFETY: Everything belongs to this target, and the clip ends whatever happens in between.
        unsafe {
            let ink = target.CreateSolidColorBrush(&D2D1_COLOR_F { r, g, b, a: 1.0 }, None)?;
            target.SetTransform(&Matrix3x2::identity());
            target.PushAxisAlignedClip(&clip, D2D1_ANTIALIAS_MODE_ALIASED);
            let result = piece.lines.iter().filter(|line| !line.text.is_empty()).try_for_each(|line| {
                let Laid { layout, start: (x, y), .. } = self.lay_out(&line.text, language, &piece.font)?;
                let (left, top) = piece.origin;
                target.SetTransform(&Matrix3x2 {
                    m11: (piece.scale * piece.stretch) as f32,
                    m12: 0.0,
                    m21: 0.0,
                    m22: piece.scale as f32,
                    m31: (left + piece.scale * line.x) as f32,
                    m32: (top + piece.scale * line.y) as f32,
                });
                let options = D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT;
                target.DrawTextLayout(Vector2 { x: -x, y: -y }, &layout, &ink, options);
                Ok(())
            });
            target.SetTransform(&Matrix3x2::identity());
            target.PopAxisAlignedClip();
            result
        }
    }
}

impl SystemFonts {
    fn tools(&self) -> Option<&Tools> {
        self.tools.get_or_init(|| Tools::new().ok()).as_ref()
    }
}

impl Fonts for SystemFonts {
    fn clusters(&self, text: &str, language: &str, font: &Font) -> Option<Vec<Cluster>> {
        self.tools()?.clusters(text, language, font).ok()
    }

    fn strip(&self, text: &str, language: &str, font: &Font) -> Option<Strip> {
        self.tools()?.strip(text, language, font).ok()
    }

    fn heights(&self, text: &str, language: &str, font: &Font) -> Vec<(f64, f64)> {
        let layout = self.tools().filter(|_| !text.is_empty()).map(|tools| tools.layout(text, language, font));
        layout.and_then(|layout| signs::heights(&layout.ok()?).ok()).unwrap_or_default()
    }

    fn draw(&self, size: (u32, u32), language: &str, pieces: &[Piece<'_>]) -> Option<Vec<Pixel>> {
        self.tools()?.draw(size, language, pieces).ok()
    }
}

#[cfg(test)]
mod tests;
