//! The way back from what decoders make to what the screen shows.

use std::fmt;

use windows::Win32::Graphics::Direct3D11::ID3D11Texture2D;

use crate::failure::Outcome;
use crate::fitting::Area;
use crate::graphics::{Colors, Graphics, Processor};

/// Turns the pictures of a decoder on the graphics card into BGRA, without changing their size.
pub struct Developer(Processor);

impl Developer {
    /// `source` is the size of what the decoder makes, and `part` that of what anybody wants of it.
    pub fn new(graphics: &Graphics, source: (u32, u32), part: (u32, u32)) -> Outcome<Self> {
        Processor::new(graphics, source, part, 60, (Colors::Video, Colors::Screen)).map(Self)
    }

    /// `layer` is the number of the picture in its texture. `target` is as large as the part, and can be drawn to.
    pub fn develop(
        &mut self,
        (source, layer): (&ID3D11Texture2D, u32),
        part: Area,
        target: &ID3D11Texture2D,
    ) -> Outcome<()> {
        self.0.convert_layer((source, layer, part), (target, Area::whole(part.size())))
    }
}

impl fmt::Debug for Developer {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Developer")
    }
}
