//! On other systems than Windows nothing can be written. What does not need any fonts still works, so that it can be
//! tested.

use screenshot_image::Pixel;

use crate::fonts::{Cluster, Font, Fonts, Piece, Strip};

/// There are none.
#[derive(Debug, Clone, Copy, Default)]
#[non_exhaustive]
pub struct SystemFonts;

impl Fonts for SystemFonts {
    fn clusters(&self, _text: &str, _language: &str, _font: &Font) -> Option<Vec<Cluster>> {
        None
    }

    fn strip(&self, _text: &str, _language: &str, _font: &Font) -> Option<Strip> {
        None
    }

    fn heights(&self, _text: &str, _language: &str, _font: &Font) -> Vec<(f64, f64)> {
        Vec::new()
    }

    fn draw(&self, _size: (u32, u32), _language: &str, _pieces: &[Piece<'_>]) -> Option<Vec<Pixel>> {
        None
    }
}
