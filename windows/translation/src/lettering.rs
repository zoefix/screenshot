//! The agreement between whoever translates and whoever writes translations into the picture.
//!
//! `screenshot-lettering` writes them, and `screenshot-translator` has them translated. Neither knows the other one: the program puts
//! both together, and tests bring a stand-in.

use screenshot_reading::{Area, Picture, Problem};

use crate::TranslationPage;

/// Has to be called again and again during long work. Fails when nobody waits for the result any more.
pub type GoOn<'a> = &'a (dyn Fn() -> Result<(), Problem> + Sync);

/// Looks at the originals of a page: how large, heavy and colorful they are, how much room there is around them, and which of them
/// belong together.
pub trait Letterer: Send + Sync {
    /// Measures a page. `wanted` are the blocks that are going to be written, or None for all that are not kept. The others limit the
    /// room of these.
    fn measure(
        &self,
        picture: &Picture,
        page: &TranslationPage,
        wanted: Option<&[u32]>,
        go_on: GoOn<'_>,
    ) -> Result<Box<dyn Layout>, Problem>;
}

/// A page whose originals have been measured.
pub trait Layout: Send + Sync {
    /// About how many characters of the target language have room in the place of a block. 0 for one that cannot be written in the
    /// picture, for instance because it is slanted.
    fn capacity(&self, id: u32) -> u32;

    /// Takes the originals off, each from the part of the picture that is around it.
    fn erase(&self, picture: &Picture, go_on: GoOn<'_>) -> Result<Box<dyn Scribe>, Problem>;
}

/// A text in its place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    pub id: u32,
    /// Not everything has found room.
    pub is_truncated: bool,
    /// Without a place it can only be read apart from the picture.
    pub has_place: bool,
}

/// Pictures of blocks. Pixels are BGRA, premultiplied, without gaps between the rows, and transparent wherever the picture shows
/// through.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Atlas {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
    pub blocks: Vec<Lettered>,
}

/// Where the picture of a block belongs, and where it is in the atlas. Both are just as large, in whole pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lettered {
    pub id: u32,
    pub area: Area,
    pub place: Area,
}

/// A page without its originals, and ready for translations.
pub trait Scribe: Send {
    /// Sets these texts in their places, all that there are at this moment together, because what belongs together gets the same size. A
    /// text takes the place of an earlier one for the same block.
    fn set(&mut self, texts: &[(u32, &str)]) -> Vec<Draft>;

    /// Draws blocks that were set, in as few atlases as possible. Those without a place are left out.
    fn draw(&mut self, ids: &[u32]) -> Vec<Atlas>;
}
