//! What everybody else gets to see of all this.

use std::fmt;
use std::sync::Arc;

use screenshot_reading::{Picture, Problem};
use screenshot_translation::{GoOn, Layout, Letterer, Scribe, TranslationPage};

use crate::erased::erase;
use crate::fonts::Fonts;
use crate::hand::Hands;
use crate::page::{Block, MeasuredPage, measure};
use crate::scribe::PageScribe;
use crate::system::SystemFonts;

/// Writes translations with DirectWrite, in the fonts of Windows. On every other system there are no fonts, and then no
/// block has a place. What it has found out about the fonts is good for all pages, so it is best to have only one of
/// these.
#[derive(Clone)]
pub struct DirectWrite {
    hands: Arc<Hands>,
}

/// How large and how heavy the letters of a block seem to be.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BlockLook {
    pub id: u32,
    /// Of the font, in points.
    pub size: f64,
    /// 400 for ordinary letters and 700 for bold ones.
    pub weight: f64,
}

impl DirectWrite {
    /// Writes with other fonts.
    pub fn with(fonts: Arc<dyn Fonts>) -> Self {
        Self { hands: Arc::new(Hands::new(fonts)) }
    }

    /// What is measured in a page, for checks that know how its texts were written.
    pub fn looks(&self, picture: &Picture, page: &TranslationPage) -> Result<Vec<BlockLook>, Problem> {
        let page = measure(&self.hands, picture, page, None, &|| Ok(()))?;
        let looks = page.blocks.iter().map(|(id, Block { style, .. })| BlockLook {
            id: *id,
            size: style.size,
            weight: style.weight,
        });
        Ok(looks.collect())
    }
}

impl Default for DirectWrite {
    fn default() -> Self {
        Self::with(Arc::new(SystemFonts::default()))
    }
}

impl fmt::Debug for DirectWrite {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("DirectWrite").finish_non_exhaustive()
    }
}

impl Letterer for DirectWrite {
    fn measure(
        &self,
        picture: &Picture,
        page: &TranslationPage,
        wanted: Option<&[u32]>,
        go_on: GoOn<'_>,
    ) -> Result<Box<dyn Layout>, Problem> {
        Ok(Box::new(PageLayout { page: Arc::new(measure(&self.hands, picture, page, wanted, go_on)?) }))
    }
}

/// A page whose originals have been measured.
#[derive(Debug)]
struct PageLayout {
    page: Arc<MeasuredPage>,
}

impl Layout for PageLayout {
    fn capacity(&self, id: u32) -> u32 {
        self.page.capacity(id).try_into().unwrap_or(u32::MAX)
    }

    fn erase(&self, picture: &Picture, go_on: GoOn<'_>) -> Result<Box<dyn Scribe>, Problem> {
        let page = &self.page;
        if (picture.width(), picture.height()) != page.size {
            return Err(Problem::Picture);
        }
        let grounds = erase(picture, &page.openings, &page.wanted, page.scale, go_on)?;
        Ok(Box::new(PageScribe::new(page.clone(), grounds)))
    }
}

#[cfg(test)]
mod tests;
