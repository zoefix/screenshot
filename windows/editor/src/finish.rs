//! The finished picture, before its look is put around it.

use screenshot_model::MarkDocument;
use screenshot_output::Shot;
use screenshot_painter::{Easel, Picture};
use windows::Win32::Foundation::E_FAIL;
use windows::core::{Error, Result};

use crate::turn::{cut, turned};

/// What somebody has made of a capture: turned, flipped, cropped, and with all marks painted into it. What was cut off or
/// covered is not in the result any more.
pub fn finished(original: &Shot, document: &mut MarkDocument) -> Result<Shot> {
    let frame = document.frame();
    let mut shot = frame.map_or_else(|| original.clone(), |frame| turned(original, frame.turns, frame.flipped));
    if !document.is_empty() {
        let (width, height) = (shot.width as usize, shot.height as usize);
        let pixels = std::mem::take(&mut shot.pixels);
        let wrong = || Error::new(E_FAIL, "the picture has another size");
        let mut picture = Picture::new(width, height, pixels).ok_or_else(wrong)?;
        Easel::new()?.flatten(document, &mut picture, (0.0, 0.0), shot.scale)?;
        shot.pixels = picture.pixels;
    }
    let Some(frame) = frame else { return Ok(shot) };
    let (crop, scale) = (frame.crop, shot.scale);
    let side = |length: f64| (length * scale).round() as u32;
    let is_whole = (side(crop.width), side(crop.height)) == (shot.width, shot.height);
    if !is_whole {
        shot = cut(&shot, crop.x * scale, crop.y * scale, crop.width * scale, crop.height * scale);
    }
    // Its own corners are gone, at least some of them.
    shot.is_shaped &= is_whole && frame.turns == 0 && !frame.flipped;
    Ok(shot)
}
