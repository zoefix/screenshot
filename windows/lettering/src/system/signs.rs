//! Hears from DirectWrite which signs it would draw, to know how high each of them is.

use std::ffi::c_void;
use std::slice;
use std::sync::{Arc, Mutex};

use windows::Win32::Foundation::E_NOTIMPL;
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FONT_METRICS, DWRITE_GLYPH_METRICS, DWRITE_GLYPH_RUN, DWRITE_GLYPH_RUN_DESCRIPTION, DWRITE_MATRIX,
    DWRITE_MEASURING_MODE, DWRITE_STRIKETHROUGH, DWRITE_UNDERLINE, IDWriteInlineObject, IDWritePixelSnapping_Impl,
    IDWriteTextLayout, IDWriteTextRenderer, IDWriteTextRenderer_Impl,
};
use windows::core::{BOOL, IUnknown, Ref, Result, implement};

use crate::waiting::held;

/// From where to where a sign goes, upwards from the line that it stands on.
type Height = (f64, f64);

/// Draws nothing, and only remembers.
#[implement(IDWriteTextRenderer)]
struct Listener {
    heights: Arc<Mutex<Vec<Height>>>,
}

/// Of all signs in a layout that can be seen, in the unit of its sizes.
pub(super) fn heights(layout: &IDWriteTextLayout) -> Result<Vec<Height>> {
    let heights = Arc::new(Mutex::new(Vec::new()));
    let listener: IDWriteTextRenderer = Listener { heights: heights.clone() }.into();
    // SAFETY: The listener lives until the call returns, and needs nothing else.
    unsafe { layout.Draw(None, &listener, 0.0, 0.0)? };
    let found = std::mem::take(&mut *held(&heights));
    Ok(found)
}

/// # Safety
/// The run and everything that it points to have to be valid.
unsafe fn measured(run: &DWRITE_GLYPH_RUN) -> Result<Vec<Height>> {
    let count = run.glyphCount as usize;
    let Some(face) = (*run.fontFace).as_ref().filter(|_| count > 0 && !run.glyphIndices.is_null()) else {
        return Ok(Vec::new());
    };
    let (mut font, mut signs) = (DWRITE_FONT_METRICS::default(), vec![DWRITE_GLYPH_METRICS::default(); count]);
    // SAFETY: There is a place for each of the signs, and the run has as many offsets unless it has none at all.
    let offsets = unsafe {
        face.GetMetrics(&mut font);
        face.GetDesignGlyphMetrics(run.glyphIndices, run.glyphCount, signs.as_mut_ptr(), run.isSideways.as_bool())?;
        if run.glyphOffsets.is_null() { &[][..] } else { slice::from_raw_parts(run.glyphOffsets, count) }
    };
    let unit = f64::from(run.fontEmSize) / f64::from(font.designUnitsPerEm.max(1));
    let height = |(index, sign): (usize, &DWRITE_GLYPH_METRICS)| {
        let start = i64::from(sign.verticalOriginY);
        let top = start - i64::from(sign.topSideBearing);
        let bottom = start - i64::from(sign.advanceHeight) + i64::from(sign.bottomSideBearing);
        let lift = offsets.get(index).map_or(0.0, |offset| f64::from(offset.ascenderOffset));
        (top > bottom).then_some((bottom as f64 * unit + lift, top as f64 * unit + lift))
    };
    Ok(signs.iter().enumerate().filter_map(height).collect())
}

impl IDWritePixelSnapping_Impl for Listener_Impl {
    fn IsPixelSnappingDisabled(&self, _context: *const c_void) -> Result<BOOL> {
        Ok(BOOL::from(true))
    }

    fn GetCurrentTransform(&self, _context: *const c_void, transform: *mut DWRITE_MATRIX) -> Result<()> {
        let none = DWRITE_MATRIX { m11: 1.0, m12: 0.0, m21: 0.0, m22: 1.0, dx: 0.0, dy: 0.0 };
        // SAFETY: The system has a place for the answer.
        unsafe { transform.write(none) };
        Ok(())
    }

    fn GetPixelsPerDip(&self, _context: *const c_void) -> Result<f32> {
        Ok(1.0)
    }
}

impl IDWriteTextRenderer_Impl for Listener_Impl {
    fn DrawGlyphRun(
        &self,
        _context: *const c_void,
        _x: f32,
        _y: f32,
        _mode: DWRITE_MEASURING_MODE,
        run: *const DWRITE_GLYPH_RUN,
        _description: *const DWRITE_GLYPH_RUN_DESCRIPTION,
        _effect: Ref<IUnknown>,
    ) -> Result<()> {
        // SAFETY: The system gives a run that is valid during the call.
        let heights = unsafe { run.as_ref().map(|run| measured(run)) };
        held(&self.heights).extend(heights.transpose()?.unwrap_or_default());
        Ok(())
    }

    fn DrawUnderline(
        &self,
        _context: *const c_void,
        _x: f32,
        _y: f32,
        _underline: *const DWRITE_UNDERLINE,
        _effect: Ref<IUnknown>,
    ) -> Result<()> {
        Ok(())
    }

    fn DrawStrikethrough(
        &self,
        _context: *const c_void,
        _x: f32,
        _y: f32,
        _line: *const DWRITE_STRIKETHROUGH,
        _effect: Ref<IUnknown>,
    ) -> Result<()> {
        Ok(())
    }

    fn DrawInlineObject(
        &self,
        _context: *const c_void,
        _x: f32,
        _y: f32,
        _object: Ref<IDWriteInlineObject>,
        _is_sideways: BOOL,
        _is_leftward: BOOL,
        _effect: Ref<IUnknown>,
    ) -> Result<()> {
        Err(E_NOTIMPL.into())
    }
}
