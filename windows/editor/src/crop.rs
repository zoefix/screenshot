//! What is going to be left of an image, while somebody is still choosing.

use screenshot_model::{MarkArea, MarkPoint};
use serde::{Deserialize, Serialize};

use crate::area::{Frame, Handle, Keys};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Ratio {
    #[default]
    Free,
    Original,
    Square,
    FourThree,
    ThreeTwo,
    Wide,
    Tall,
}

impl Ratio {
    /// Width divided by height, or nothing for any.
    fn value(self, bounds: &MarkArea) -> Option<f64> {
        Some(match self {
            Self::Free => return None,
            Self::Original => bounds.width / bounds.height.max(1.0),
            Self::Square => 1.0,
            Self::FourThree => 4.0 / 3.0,
            Self::ThreeTwo => 3.0 / 2.0,
            Self::Wide => 16.0 / 9.0,
            Self::Tall => 9.0 / 16.0,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Crop {
    frame: Frame,
    pub ratio: Ratio,
    /// Pixels of the image for each point.
    scale: f64,
}

impl Crop {
    pub fn new(area: MarkArea, bounds: MarkArea, scale: f64) -> Self {
        Self { frame: Frame::new(area, bounds), ratio: Ratio::Free, scale }
    }

    /// On whole pixels.
    pub fn area(&self) -> MarkArea {
        let MarkArea { x, y, width, height } = self.frame.area();
        let scale = self.scale;
        let (left, top) = ((x * scale).round(), (y * scale).round());
        let (right, bottom) = (((x + width) * scale).round(), ((y + height) * scale).round());
        let (width, height) = ((right - left).max(1.0), (bottom - top).max(1.0));
        MarkArea { x: left / scale, y: top / scale, width: width / scale, height: height / scale }
    }

    /// The largest area with this shape that fits into the current one, in its middle.
    pub fn choose(&mut self, ratio: Ratio) {
        self.ratio = ratio;
        let area = self.frame.area();
        if let Some(value) = ratio.value(&self.frame.bounds()) {
            let width = area.width.min(area.height * value);
            let height = width / value;
            let (x, y) = (area.x + (area.width - width) / 2.0, area.y + (area.height - height) / 2.0);
            self.frame.select(MarkArea { x, y, width, height });
        }
    }

    pub fn reset(&mut self) {
        self.ratio = Ratio::Free;
        self.frame.select(self.frame.bounds());
    }

    /// `reach` is how near a side the pointer has to be, in points of the image.
    pub fn press(&mut self, at: MarkPoint, reach: f64) -> bool {
        self.frame.press(at, reach)
    }

    pub fn drag(&mut self, to: MarkPoint, keys: Keys) {
        let keeps_shape = keys.keeps_shape || self.ratio != Ratio::Free;
        self.frame.drag(to, Keys { keeps_shape, ..keys });
    }

    pub fn release(&mut self) {
        self.frame.release();
    }

    /// In pixels.
    pub fn nudge(&mut self, dx: f64, dy: f64) {
        self.frame.nudge(dx / self.scale, dy / self.scale);
    }

    /// Moves the right and the bottom side, in pixels. With a shape both of them go along.
    pub fn grow(&mut self, dx: f64, dy: f64) {
        let (area, bounds, least) = (self.frame.area(), self.frame.bounds(), 1.0 / self.scale);
        let Some(value) = self.ratio.value(&bounds) else {
            return self.frame.grow(dx / self.scale, dy / self.scale, least);
        };
        let most = (bounds.x + bounds.width - area.x).min((bounds.y + bounds.height - area.y) * value);
        let width = (area.width + (dx + dy * value) / self.scale).min(most).max(least);
        self.frame.select(MarkArea { width, height: width / value, ..area });
    }

    pub fn is_moving(&self) -> bool {
        self.frame.is_moving()
    }

    pub fn handle(&self, at: MarkPoint, reach: f64) -> Option<Handle> {
        self.frame.handle(at, reach)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BOUNDS: MarkArea = MarkArea { x: 0.0, y: 0.0, width: 200.0, height: 100.0 };

    #[test]
    fn takes_a_shape_in_its_middle() {
        let mut crop = Crop::new(BOUNDS, BOUNDS, 2.0);
        crop.choose(Ratio::Square);
        assert_eq!(crop.area(), MarkArea { x: 50.0, y: 0.0, width: 100.0, height: 100.0 });
        crop.nudge(-20.0, 0.0);
        crop.grow(-10.0, 0.0);
        assert_eq!(crop.area(), MarkArea { x: 40.0, y: 0.0, width: 95.0, height: 95.0 });
        crop.reset();
        assert_eq!((crop.area(), crop.ratio), (BOUNDS, Ratio::Free));
    }

    #[test]
    fn stays_on_whole_pixels() {
        let mut crop = Crop::new(BOUNDS, BOUNDS, 1.5);
        assert!(crop.press(MarkPoint { x: 0.0, y: 0.0 }, 6.0));
        crop.drag(MarkPoint { x: 10.3, y: 7.7 }, Keys::default());
        let MarkArea { x, y, width, height } = crop.area();
        for side in [x, y, x + width, y + height] {
            assert!((side * 1.5 - (side * 1.5).round()).abs() < 1e-9, "{side}");
        }
    }
}
