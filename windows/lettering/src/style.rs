//! How the text of a block was written on the screen, and how its translation will be.

use crate::alignment::BlockAlignment;
use crate::fonts::{Family, Font};

/// The weights that the fonts of Windows have for its interface: regular, semibold and bold. There is nothing in
/// between, and nobody writes an interface in lighter ones.
pub(crate) const WEIGHTS: [f64; 3] = [400.0, 600.0, 700.0];

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct BlockStyle {
    /// Of the font, in points.
    pub size: f64,
    /// As it was measured, from 400 to 700.
    pub weight: f64,
    pub is_monospaced: bool,
    /// Most of the original is Chinese, Japanese or Korean.
    pub is_dense: bool,
    /// `0xRRGGBB`
    pub color: u32,
    pub alignment: BlockAlignment,
    /// From one line to the next, in points. None when there was only one.
    pub line_height: Option<f64>,
    /// How much further in the first line begins, in points.
    pub indent: f64,
}

impl BlockStyle {
    /// Ordinary black text.
    pub fn new(size: f64) -> Self {
        Self {
            size,
            weight: WEIGHTS[0],
            is_monospaced: false,
            is_dense: false,
            color: 0,
            alignment: BlockAlignment::Leading,
            line_height: None,
            indent: 0.0,
        }
    }

    pub fn family(&self) -> Family {
        if self.is_monospaced { Family::Code } else { Family::Interface }
    }

    /// The letters of this style at another size.
    pub fn font(&self, size: f64) -> Font {
        Font { weight: usual_weight(self.weight), has_air: true, ..Font::new(self.family(), size) }
    }
}

/// The weight that designers would have chosen.
pub(crate) fn usual_weight(weight: f64) -> f64 {
    let distance = |known: &f64| (known - weight).abs();
    WEIGHTS.into_iter().min_by(|one, other| distance(one).total_cmp(&distance(other))).unwrap_or(weight)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_are_three_weights() {
        let weights = [300.0, 400.0, 480.0, 530.0, 640.0, 660.0, 900.0].map(usual_weight);
        assert_eq!(weights, [400.0, 400.0, 400.0, 600.0, 600.0, 700.0, 700.0]);
    }

    #[test]
    fn code_keeps_its_font() {
        let style = BlockStyle { is_monospaced: true, weight: 690.0, ..BlockStyle::new(12.0) };
        assert_eq!(style.font(11.0), Font { weight: 700.0, has_air: true, ..Font::new(Family::Code, 11.0) });
        assert_eq!(BlockStyle::new(12.0).family(), Family::Interface);
    }
}
