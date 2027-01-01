//! What the texts on a page look like, and how far their translations may reach. Everything is measured before anything
//! changes.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::thread;

use screenshot_image::{ElementMap, Image, TextLook, text_look};
use screenshot_reading::{Area, Picture, Problem};
use screenshot_translation::{GoOn, PageBlock, TranslationPage};

use crate::alignment::{BlockAlignment, Position, alignments};
use crate::erased::Opening;
use crate::families::unite;
use crate::frame::{Frame, Part};
use crate::hand::{Hand, Hands};
use crate::languages::{is_dense_block, is_leftward, is_vertical_block};
use crate::measured::{MeasuredBlock, Original};
use crate::patch::image;
use crate::room::{BlockPlace, Site, places};
use crate::setting;
use crate::space::clearing;
use crate::style::BlockStyle;
use crate::waiting::{each, meanwhile};

/// So many lines of a block are looked at. They tell enough about the rest.
const MOST_LINES: usize = 8;
/// So much code is looked at, to know the font of the comments in it. Shorter code says nothing about that.
const MOST_CODE: usize = 100;
const LEAST_CODE: usize = 8;
/// What the core can measure, in pixels per point.
const SCALES: (f64, f64) = (0.5, 8.0);
/// For a text that nobody knows the language of.
const USUAL_LANGUAGE: &str = "en";

/// What is known about a block before its translation is there.
#[derive(Debug, Clone)]
pub(crate) struct Block {
    pub style: BlockStyle,
    pub place: BlockPlace,
    /// Blocks that look alike and belong together have the same number.
    pub family: usize,
}

#[derive(Debug)]
pub(crate) struct MeasuredPage {
    /// By the identifier of the block. The translation of one that is missing here cannot be written into the picture.
    pub blocks: BTreeMap<u32, Block>,
    /// All originals that were measured.
    pub openings: Vec<Opening>,
    /// Those that are going to be written.
    pub wanted: Vec<u32>,
    /// That of the language that the page is translated into.
    pub hand: Arc<Hand>,
    /// Pixels per point.
    pub scale: f64,
    /// Of the picture, in pixels.
    pub size: (u32, u32),
}

/// A block that has letters in it.
struct Seen<'a> {
    block: &'a PageBlock,
    shape: MeasuredBlock,
    container: Option<Frame>,
}

/// Measures everything that is not kept, and what is `wanted` although it is.
pub(crate) fn measure(
    hands: &Hands,
    picture: &Picture,
    page: &TranslationPage,
    wanted: Option<&[u32]>,
    go_on: GoOn<'_>,
) -> Result<MeasuredPage, Problem> {
    let whole = Part::new(0, 0, picture.width() as i32, picture.height() as i32);
    let screen = image(picture.pixels(), whole.width(), whole).ok_or(Problem::Picture)?;
    let scale = picture.scale().clamp(SCALES.0, SCALES.1);
    let is_wanted = |block: &PageBlock| wanted.is_some_and(|wanted| wanted.contains(&block.id));
    let written = page.blocks.iter().filter(|block| !block.lines.is_empty());
    let open: Vec<&PageBlock> = written.clone().filter(|block| !block.is_kept || is_wanted(block)).collect();
    let is_code = |block: &&PageBlock| {
        block.is_kept && block.language.is_none() && !is_wanted(block) && block.text.chars().count() >= LEAST_CODE
    };
    let code: Vec<&PageBlock> = written.filter(is_code).take(MOST_CODE).collect();

    let eyes = Eyes { screen, whole, scale };
    let shape = |block: &&PageBlock| {
        let language = block.language.as_deref().or(page.source.as_deref()).unwrap_or(USUAL_LANGUAGE);
        eyes.shape(block, &hands.of(language))
    };
    let is_monospaced =
        |block: &&PageBlock| eyes.looks(block, false).iter().flatten().any(|look: &TextLook| look.is_monospaced);
    let (elements, shapes, programs) = meanwhile(go_on, || {
        thread::scope(|scope| {
            let elements = scope.spawn(|| ElementMap::new(&screen, scale).ok());
            let (shapes, programs) = (each(go_on, &open, shape), each(go_on, &code, is_monospaced));
            (elements.join().ok().flatten(), shapes, programs)
        })
    })?;
    let ground = Ground { elements, scale, whole };
    let programs = code.iter().zip(programs?).filter(|(_, is_monospaced)| *is_monospaced).map(|(block, _)| {
        let area = Frame::from(block.area).scaled(1.0 / scale);
        Program { area, container: ground.container(area), lines: block.lines.len() }
    });
    let programs: Vec<Program> = programs.collect();
    let seen = open.iter().zip(shapes?).filter_map(|(&block, shape)| {
        let mut shape = shape?;
        let container = ground.container(Frame::around(shape.lines.iter().copied())?);
        // A few letters do not show that all are as wide as each other, and Chinese ones never do. The code around them
        // does.
        shape.style.is_monospaced |= surrounds(&programs, &shape, container);
        Some(Seen { block, shape, container })
    });
    let mut seen: Vec<Seen<'_>> = seen.collect();

    let families = unite_all(&mut seen);
    let sheet = Frame::from(whole).scaled(1.0 / scale);
    align(&mut seen, page, sheet, scale);
    let sites = each(go_on, &seen, |Seen { shape, container, .. }| {
        let limits = Part::around(container.unwrap_or(sheet).scaled(scale), whole);
        let ink = Frame::around(shape.lines.iter().copied()).unwrap_or(shape.area).scaled(scale);
        let clearing = clearing(&screen, Part::around(ink, whole), limits, scale);
        Site {
            area: shape.area,
            container: *container,
            clearing: Some(Frame::from(clearing).scaled(1.0 / scale)),
            alignment: shape.style.alignment,
            middle: shape.middle,
            is_kept: false,
            is_vertical: shape.is_vertical,
        }
    })?;
    // Everything else on the page stays where it is, and nothing may be written over it.
    let others = others(page, &seen, scale).map(|area| Site { is_kept: true, ..Site::new(area) });
    let sites: Vec<Site> = sites.into_iter().chain(others).collect();
    let places = places(&sites, sheet);

    let blocks = seen
        .iter()
        .zip(places)
        .zip(families)
        .map(|((seen, place), family)| (seen.block.id, Block { style: seen.shape.style.clone(), place, family }));
    let blocks: BTreeMap<u32, Block> = blocks.collect();
    let opening = |seen: &Seen<'_>| Opening {
        id: seen.block.id,
        lines: seen.block.lines.iter().copied().map(Frame::from).collect(),
        mark: seen.block.mark.map(Frame::from),
    };
    Ok(MeasuredPage {
        openings: seen.iter().map(opening).collect(),
        wanted: blocks.keys().copied().filter(|id| wanted.is_none_or(|wanted| wanted.contains(id))).collect(),
        blocks,
        hand: hands.of(&page.target),
        scale,
        size: (picture.width(), picture.height()),
    })
}

impl MeasuredPage {
    /// About how many characters of a translation fit into the place of a block. 0 if it has none.
    pub fn capacity(&self, id: u32) -> usize {
        self.blocks.get(&id).map_or(0, |block| setting::capacity(&self.hand, &block.style, &block.place))
    }
}

/// Places of all texts that were not measured, in points.
fn others(page: &TranslationPage, seen: &[Seen<'_>], scale: f64) -> impl Iterator<Item = Frame> {
    let is_other = move |block: &&PageBlock| !seen.iter().any(|seen| seen.block.id == block.id);
    page.blocks.iter().filter(is_other).map(move |block| Frame::from(block.area).scaled(1.0 / scale))
}

fn unite_all(seen: &mut [Seen<'_>]) -> Vec<usize> {
    let mut shapes: Vec<MeasuredBlock> = seen.iter().map(|seen| seen.shape.clone()).collect();
    let families = unite(&mut shapes);
    for (seen, shape) in seen.iter_mut().zip(shapes) {
        seen.shape = shape;
    }
    families
}

fn align(seen: &mut [Seen<'_>], page: &TranslationPage, sheet: Frame, scale: f64) {
    let position = |seen: &Seen<'_>| Position {
        lines: seen.shape.lines.clone(),
        container: seen.container,
        size: seen.shape.style.size,
    };
    let positions: Vec<Position> = seen.iter().map(position).collect();
    let fixed: Vec<Frame> = others(page, seen, scale).collect();
    for (seen, alignment) in seen.iter_mut().zip(alignments(&positions, Some(sheet), &fixed)) {
        let source = seen.block.language.as_deref().or(page.source.as_deref());
        // The columns of a text that runs down begin on the right.
        let alignment = if seen.shape.is_vertical {
            BlockAlignment::Trailing
        } else {
            turned(alignment, seen.shape.lines.len() > 1, source, &page.target)
        };
        seen.shape.style.alignment = alignment;
        if alignment != BlockAlignment::Leading {
            seen.shape.style.indent = 0.0;
        }
    }
}

/// Paragraphs begin on the other side when their translation runs the other way. A single line stays at its edge.
fn turned(alignment: BlockAlignment, is_paragraph: bool, source: Option<&str>, target: &str) -> BlockAlignment {
    let is_turned = source.is_some_and(|source| is_leftward(source) != is_leftward(target));
    if !is_paragraph || !is_turned || alignment == BlockAlignment::Center {
        return alignment;
    }
    if is_leftward(target) { BlockAlignment::Trailing } else { BlockAlignment::Leading }
}

/// Looks at letters, with the help of the core.
struct Eyes<'a> {
    screen: Image<'a>,
    whole: Part,
    scale: f64,
}

impl Eyes<'_> {
    /// What the core sees in the first lines of a block.
    fn looks(&self, block: &PageBlock, is_dense: bool) -> Vec<Option<TextLook>> {
        let look = |line: &Area| {
            let line = Part::around((*line).into(), self.whole);
            text_look(&self.screen, line.into(), self.scale, is_dense)
        };
        let mut looks: Vec<Option<TextLook>> = block.lines.iter().take(MOST_LINES).map(look).collect();
        if let (Some(_), Some(line), Some(Some(look))) = (block.mark, block.lines.first(), looks.first_mut()) {
            leave_mark_out(look, Frame::from(*line));
        }
        looks
    }

    fn shape(&self, block: &PageBlock, hand: &Hand) -> Option<MeasuredBlock> {
        let (is_dense, is_vertical) = (is_dense_block(block), is_vertical_block(block));
        let looks = self.looks(block, is_dense);
        let boxes: Vec<Frame> = block.lines.iter().map(|line| Frame::from(*line).scaled(1.0 / self.scale)).collect();
        let original =
            Original { text: &block.text, looks: &looks, boxes: &boxes, is_dense, is_vertical, scale: self.scale };
        MeasuredBlock::new(&original, hand)
    }
}

/// The core has taken the mark in front of a line for a letter, because it is as close as one. Where the line begins is
/// only known to about a tenth of its height.
fn leave_mark_out(look: &mut TextLook, line: Frame) {
    let (start, end) = (line.left as i32, look.ink.x + look.ink.width);
    if f64::from(look.ink.x) < line.left - line.height() / 10.0 && start < end {
        (look.ink.x, look.ink.width) = (start, end - start);
    }
}

/// What texts stand on: buttons, cards, cells, fields.
struct Ground {
    elements: Option<ElementMap>,
    scale: f64,
    whole: Part,
}

impl Ground {
    /// The smallest thing around all of an area, both in points.
    fn container(&self, area: Frame) -> Option<Frame> {
        let area = area.scaled(self.scale);
        let (x, y) = (area.middle_x() as i32, area.middle_y() as i32);
        let things = self.elements.as_ref()?.at(x, y, self.whole.into());
        let mut things = things.into_iter().map(|thing| Frame::from(Part::from(thing)));
        let around = things.find(|thing| thing.grown(1.0, 1.0).contains(area))?;
        Some(around.scaled(1.0 / self.scale))
    }
}

/// Code in letters that are all as wide as each other. In points.
struct Program {
    area: Frame,
    container: Option<Frame>,
    lines: usize,
}

/// Whether a text is a comment in code. A command may also be shown below an ordinary sentence, but on something of its
/// own.
fn surrounds(programs: &[Program], shape: &MeasuredBlock, container: Option<Frame>) -> bool {
    let near = shape.area.grown(40.0 * shape.style.size, 4.0 * shape.style.size);
    let is_near = |program: &&Program| program.container == container && program.area.shared_with(near).is_some();
    let lines: usize = programs.iter().filter(is_near).map(|program| program.lines).sum();
    lines >= if container.is_none() { 3 } else { 1 }
}

#[cfg(test)]
mod tests;
