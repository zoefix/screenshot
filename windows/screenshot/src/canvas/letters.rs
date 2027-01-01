//! Words and symbols in the fonts of the system.

use std::fmt;

use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_FEATURE, DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_TEXT_METRICS, DWRITE_TEXT_RANGE, DWriteCreateFactory, IDWriteFactory,
    IDWriteFontCollection, IDWriteTextLayout,
};
use windows::core::{BOOL, PCWSTR, Result, w};

use crate::contrast::Contrast;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weight {
    Regular,
    Strong,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Font {
    /// The font of the system's interface, with digits that all have the same width.
    Words(f32, Weight),
    /// The symbols of the system.
    Symbols(f32),
}

pub struct Letters {
    writing: IDWriteFactory,
    words: PCWSTR,
    symbols: PCWSTR,
}

impl fmt::Debug for Letters {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Letters").finish_non_exhaustive()
    }
}

/// The first one if the system has it, otherwise the second.
fn best(fonts: &IDWriteFontCollection, new: PCWSTR, old: PCWSTR) -> PCWSTR {
    let (mut index, mut exists) = (0, BOOL(0));
    // SAFETY: Both places are valid during the call.
    let result = unsafe { fonts.FindFamilyName(new, &mut index, &mut exists) };
    if result.is_ok() && exists.as_bool() { new } else { old }
}

impl Letters {
    pub fn new() -> Result<Self> {
        let mut fonts = None;
        // SAFETY: As above.
        let writing: IDWriteFactory = unsafe {
            let writing: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
            writing.GetSystemFontCollection(&mut fonts, false)?;
            writing
        };
        // The fonts of Windows 11, and those of the systems before it. The symbols have the same numbers in both.
        let find = |new, old| fonts.as_ref().map_or(old, |fonts| best(fonts, new, old));
        let words = find(w!("Segoe UI Variable Text"), w!("Segoe UI"));
        let symbols = find(w!("Segoe Fluent Icons"), w!("Segoe MDL2 Assets"));
        Ok(Self { writing, words, symbols })
    }

    /// Words in a font, and how much room they take.
    pub fn lay_out(&self, text: &str, font: Font) -> Result<(IDWriteTextLayout, f32, f32)> {
        self.lay_out_within(text, font, 4096.0)
    }

    /// The same in as many lines as it takes.
    pub fn lay_out_within(&self, text: &str, font: Font, width: f32) -> Result<(IDWriteTextLayout, f32, f32)> {
        let units: Vec<u16> = text.encode_utf16().collect();
        let (family, size, weight) = match font {
            Font::Words(size, Weight::Regular) => (self.words, size, DWRITE_FONT_WEIGHT_NORMAL),
            Font::Words(size, Weight::Strong) => (self.words, size, DWRITE_FONT_WEIGHT_SEMI_BOLD),
            // The system makes the lines of a font thicker that has no bold letters.
            Font::Symbols(size) if Contrast::current() == Contrast::High => {
                (self.symbols, size, DWRITE_FONT_WEIGHT_BOLD)
            }
            Font::Symbols(size) => (self.symbols, size, DWRITE_FONT_WEIGHT_NORMAL),
        };
        let (style, stretch) = (DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_STRETCH_NORMAL);
        // SAFETY: All pointers are valid during the calls.
        unsafe {
            let format = self.writing.CreateTextFormat(family, None, weight, style, stretch, size, w!(""))?;
            let layout = self.writing.CreateTextLayout(&units, &format, width, 256.0)?;
            if matches!(font, Font::Words(..)) {
                let typography = self.writing.CreateTypography()?;
                typography.AddFontFeature(DWRITE_FONT_FEATURE {
                    nameTag: DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES,
                    parameter: 1,
                })?;
                layout
                    .SetTypography(&typography, DWRITE_TEXT_RANGE { startPosition: 0, length: units.len() as u32 })?;
            }
            let mut metrics = DWRITE_TEXT_METRICS::default();
            layout.GetMetrics(&mut metrics)?;
            Ok((layout, metrics.widthIncludingTrailingWhitespace, metrics.height))
        }
    }
}
