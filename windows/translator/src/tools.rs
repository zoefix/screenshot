//! What the program brings along.

use std::fmt;

use screenshot_reading::{Picture, Problem, Reading};
use screenshot_translation::{GoOn, Letterer};

use crate::web::Web;

/// Finds the text in a picture. It takes all of the processor, so nobody asks for two pictures at the same time.
pub type Reader<'a> = &'a (dyn Fn(&Picture, GoOn<'_>) -> Result<Reading, Problem> + Sync);

/// Makes a JPEG of pixels: BGRA, opaque and without gaps between the rows. None when the system cannot, and then a PNG
/// has to do, which takes longer to send.
pub type Jpeg<'a> = &'a (dyn Fn(&[u8], u32, u32) -> Option<Vec<u8>> + Sync);

#[derive(Clone, Copy)]
pub struct Tools<'a> {
    pub read: Reader<'a>,
    pub letterer: &'a dyn Letterer,
    pub web: &'a dyn Web,
    pub jpeg: Jpeg<'a>,
}

impl fmt::Debug for Tools<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Tools").finish_non_exhaustive()
    }
}
