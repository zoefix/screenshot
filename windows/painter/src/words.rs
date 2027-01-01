//! The text of marks: how much room it takes, and where its letters are. The same while it is typed, on the screen and in
//! the finished image.

use std::fmt;
use std::ops::Range;

use screenshot_model::MarkAlignment;
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_CLUSTER_METRICS, DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD,
    DWRITE_HIT_TEST_METRICS, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TEXT_METRICS, DWRITE_WORD_WRAPPING_NO_WRAP, IDWriteTextLayout,
};
use windows::core::{BOOL, Result, w};

use crate::easel::Easel;

/// More than any text on a picture is wide or high, in pixels.
const ENDLESS: f32 = 1.0e6;

impl Easel {
    /// Lengths are pixels. Lines break only where the user has broken them.
    pub(crate) fn lay_out(
        &self,
        text: &str,
        size: f32,
        alignment: MarkAlignment,
        (width, height): (f32, f32),
    ) -> Result<IDWriteTextLayout> {
        let units: Vec<u16> = text.encode_utf16().collect();
        // SAFETY: All pointers are valid during the calls.
        unsafe {
            let format = self.writing.CreateTextFormat(
                w!("Segoe UI Variable Text"),
                None,
                DWRITE_FONT_WEIGHT_SEMI_BOLD,
                DWRITE_FONT_STYLE_NORMAL,
                DWRITE_FONT_STRETCH_NORMAL,
                size,
                w!(""),
            )?;
            format.SetTextAlignment(match alignment {
                MarkAlignment::Leading => DWRITE_TEXT_ALIGNMENT_LEADING,
                MarkAlignment::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                MarkAlignment::Trailing => DWRITE_TEXT_ALIGNMENT_TRAILING,
            })?;
            format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            self.writing.CreateTextLayout(&units, &format, width, height)
        }
    }

    /// The room that a text takes, in points.
    pub fn measure(&self, text: &str, size: f64) -> (f64, f64) {
        let layout = self.lay_out(text, size as f32, MarkAlignment::Leading, (ENDLESS, ENDLESS));
        let mut metrics = DWRITE_TEXT_METRICS::default();
        // SAFETY: Only fills in the numbers.
        let result = layout.and_then(|layout| unsafe { layout.GetMetrics(&mut metrics) });
        match result {
            Ok(()) => {
                (f64::from(metrics.widthIncludingTrailingWhitespace).ceil() + 1.0, f64::from(metrics.height).ceil())
            }
            // Without a font there is still a place for the text.
            Err(_) => (size, (size * 1.33).ceil()),
        }
    }

    /// A text that is being typed, in an area of this size. Lengths are pixels.
    pub fn letters(&self, text: &str, size: f32, alignment: MarkAlignment, area: (f32, f32)) -> Result<LetterPlaces> {
        LetterPlaces::new(self.lay_out(text, size, alignment, area)?, text)
    }
}

/// Where the letters of a text are. Places in the text are counted in bytes, lengths in pixels from the top left corner.
pub struct LetterPlaces {
    layout: IDWriteTextLayout,
    /// The byte at which each unit of the system begins, and at last the length of the text.
    bytes: Vec<usize>,
    stops: Vec<usize>,
}

impl fmt::Debug for LetterPlaces {
    /// Without the text: what people write on their images does not belong in a log.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("LetterPlaces").finish_non_exhaustive()
    }
}

/// A box: left, top, width and height.
pub type Spot = [f32; 4];

impl LetterPlaces {
    fn new(layout: IDWriteTextLayout, text: &str) -> Result<Self> {
        let mut bytes = Vec::with_capacity(text.len() + 1);
        for (at, letter) in text.char_indices() {
            bytes.extend(std::iter::repeat_n(at, letter.len_utf16()));
        }
        bytes.push(text.len());

        let mut clusters = vec![DWRITE_CLUSTER_METRICS::default(); bytes.len()];
        let mut count = 0;
        // SAFETY: There cannot be more clusters than units.
        unsafe { layout.GetClusterMetrics(Some(&mut clusters), &mut count)? };
        let (mut stops, mut unit) = (vec![0], 0);
        for cluster in &clusters[..(count as usize).min(clusters.len())] {
            unit += usize::from(cluster.length);
            stops.push(bytes[unit.min(bytes.len() - 1)]);
        }
        stops.dedup();
        Ok(Self { layout, bytes, stops })
    }

    /// All places between two letters as people see them.
    pub fn stops(&self) -> &[usize] {
        &self.stops
    }

    fn unit(&self, byte: usize) -> u32 {
        self.bytes.partition_point(|&start| start < byte).min(self.bytes.len() - 1) as u32
    }

    /// Where the caret stands.
    pub fn caret(&self, byte: usize) -> Spot {
        let (mut x, mut y, mut metrics) = (0.0, 0.0, DWRITE_HIT_TEST_METRICS::default());
        // SAFETY: Only fills in the numbers.
        let result = unsafe { self.layout.HitTestTextPosition(self.unit(byte), false, &mut x, &mut y, &mut metrics) };
        if result.is_ok() { [x, y, 0.0, metrics.height] } else { [0.0; 4] }
    }

    /// The place between two letters that is nearest to a point.
    pub fn nearest(&self, x: f32, y: f32) -> usize {
        let (mut is_trailing, mut is_inside) = (BOOL(0), BOOL(0));
        let mut metrics = DWRITE_HIT_TEST_METRICS::default();
        // SAFETY: Only fills in the numbers.
        let result = unsafe { self.layout.HitTestPoint(x, y, &mut is_trailing, &mut is_inside, &mut metrics) };
        if result.is_err() {
            return 0;
        }
        let unit = metrics.textPosition + if is_trailing.as_bool() { metrics.length } else { 0 };
        self.bytes[(unit as usize).min(self.bytes.len() - 1)]
    }

    /// The same column one line further up or down. Above the first line is its beginning, and below the last one its end.
    pub fn line_away(&self, byte: usize, is_down: bool) -> usize {
        let [x, y, _, height] = self.caret(byte);
        let target = if is_down { y + height * 1.5 } else { y - height * 0.5 };
        let end = self.bytes.last().copied().unwrap_or(0);
        if target < 0.0 {
            return 0;
        }
        let last = self.caret(end);
        if target > last[1] + last[3] { end } else { self.nearest(x, target) }
    }

    /// The beginning or the end of the line.
    pub fn line_end(&self, byte: usize, is_end: bool) -> usize {
        let [_, y, _, height] = self.caret(byte);
        self.nearest(if is_end { ENDLESS } else { -1.0 }, y + height / 2.0)
    }

    /// The boxes around some of the letters, one for each line.
    pub fn boxes(&self, range: &Range<usize>) -> Vec<Spot> {
        let (from, to) = (self.unit(range.start), self.unit(range.end));
        let mut metrics = vec![DWRITE_HIT_TEST_METRICS::default(); self.bytes.len() + 1];
        let mut count = 0;
        // SAFETY: There is a place for every letter, which is more than there can be boxes.
        let result = unsafe {
            self.layout.HitTestTextRange(from, to.saturating_sub(from), 0.0, 0.0, Some(&mut metrics), &mut count)
        };
        if result.is_err() || from >= to {
            return Vec::new();
        }
        metrics[..(count as usize).min(metrics.len())]
            .iter()
            .map(|one| [one.left, one.top, one.width, one.height])
            .collect()
    }
}
