//! What was behind the letters of some blocks. Only the pixels that are different without them are kept, so the copy of
//! the picture on which they were taken off lives no longer than a moment.

use std::collections::{BTreeMap, BTreeSet};

use screenshot_image::{Erased, ImageMut, Pixel, Rect, erase_text};
use screenshot_reading::{Picture, Problem};
use screenshot_translation::GoOn;

use crate::frame::{Frame, Part};
use crate::patch::{self, Neighbor, Pair, Patch};
use crate::waiting::{each, meanwhile};

/// Where the letters of a block are, in pixels of the picture.
#[derive(Debug, Clone)]
pub(crate) struct Opening {
    pub id: u32,
    /// The box of each line.
    pub lines: Vec<Frame>,
    /// A bullet or a number in front of them, which stays.
    pub mark: Option<Frame>,
}

/// What is there without the letters of a block.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Ground {
    pub patch: Patch,
    /// Behind the letters is a photo or a pattern: the darkest and the lightest gray of it. None on even colors.
    pub grays: Option<(u8, u8)>,
}

/// A line of a block, in pixels of the copy.
struct Line {
    id: u32,
    area: Part,
}

/// Takes off the letters of `open`, and keeps what was behind those of `wanted`, which are some or all of them. The
/// others have to go at the same time, or what is made up on a photo would contain parts of their letters. By the
/// identifier of the block. One is missing when its letters could not be taken off.
pub(crate) fn erase(
    picture: &Picture,
    open: &[Opening],
    wanted: &[u32],
    scale: f64,
    go_on: GoOn<'_>,
) -> Result<BTreeMap<u32, Ground>, Problem> {
    let whole = Part::new(0, 0, picture.width() as i32, picture.height() as i32);
    let wanted: Vec<&Opening> = open.iter().filter(|opening| wanted.contains(&opening.id)).collect();
    let boxes: Vec<Frame> = wanted.iter().flat_map(|opening| opening.lines.iter().copied()).collect();
    let part = patch::surroundings(&boxes, whole, scale);
    if part.is_empty() {
        return Ok(BTreeMap::new());
    }
    let original = patch::image(picture.pixels(), whole.width(), part).ok_or(Problem::Picture)?;
    let place = |area: &Frame| Part::around(*area, part).moved(-part.left, -part.top);
    let lines = open.iter().flat_map(|opening| {
        let areas = opening.lines.iter().map(place).filter(|area| !area.is_empty());
        areas.map(move |area| Line { id: opening.id, area })
    });
    let lines: Vec<Line> = lines.collect();

    let (pixels, kinds) = meanwhile(go_on, || -> Result<(Vec<Pixel>, Vec<Erased>), Problem> {
        let mut pixels: Vec<Pixel> = Vec::new();
        pixels.try_reserve_exact(original.width() * original.height()).map_err(|_| Problem::Failed)?;
        (0..original.height()).for_each(|y| pixels.extend_from_slice(original.row(y)));
        let (width, height) = (original.width(), original.height());
        let boxes: Vec<Rect> = lines.iter().map(|line| line.area.into()).collect();
        let copy = ImageMut::new(pixels.as_flattened_mut(), width, height, width * size_of::<Pixel>());
        let kinds = copy.and_then(|mut copy| erase_text(&mut copy, &boxes, scale)).map_err(|_| Problem::Failed)?;
        Ok((pixels, kinds))
    })??;
    let erased = patch::image(pixels.as_flattened(), part.width(), Part::new(0, 0, part.width(), part.height()));
    let pair = Pair { original, erased: erased.ok_or(Problem::Failed)? };
    let uneven: BTreeSet<u32> =
        lines.iter().zip(&kinds).filter(|(_, kind)| **kind == Erased::Texture).map(|(line, _)| line.id).collect();

    let grounds = each(go_on, &wanted, |opening| {
        let mark = opening.mark.as_ref().map(place).filter(|mark| !mark.is_empty());
        let ground = ground(opening.id, mark, &lines, &pair, (part.left, part.top), scale);
        let grays = if uneven.contains(&opening.id) { patch::grays(&pair.erased, &ground.1) } else { None };
        (opening.id, Ground { patch: ground.0, grays })
    })?;
    Ok(grounds.into_iter().filter(|(_, ground)| !ground.patch.is_empty()).collect())
}

/// The pixels that have changed around the lines of a block, and these lines. `origin` is where the copy begins in the
/// picture.
fn ground(
    id: u32,
    mark: Option<Part>,
    lines: &[Line],
    pair: &Pair<'_>,
    origin: (i32, i32),
    scale: f64,
) -> (Patch, Vec<Part>) {
    let mut own: Vec<Part> = lines.iter().filter(|line| line.id == id).map(|line| line.area).collect();
    let reach = own.iter().map(|line| patch::reach(line, scale)).max().unwrap_or_default();
    let near = own.iter().fold(Part::default(), |all, line| all.joined(*line)).grown(2 * reach);
    let others = lines.iter().filter(|line| line.id != id && !line.area.shared_with(near).is_empty());
    let mut neighbors: Vec<Neighbor> =
        others.map(|line| Neighbor { area: line.area, is_earlier: line.id < id }).collect();
    // The core may have taken the mark off together with the letters.
    if let Some((first, mark)) = own.first_mut().zip(mark) {
        let (line, mark) = patch::divided(*first, mark, pair);
        *first = line;
        neighbors.push(Neighbor { area: mark, is_earlier: true });
    }
    (Patch::new(&own, &neighbors, pair, origin, scale), own)
}
