//! Shows marks above a picture while they are edited. Only what has changed is painted again, and by the same code that makes
//! the finished image, so nothing can look different later.

use std::fmt;

use screenshot_model::{MarkArea, MarkCommand, MarkDocument, MarkLevel, MarkPath, MarkPicture, MarkStep};
use windows::Win32::Graphics::Direct2D::ID2D1DeviceContext;
use windows::core::Result;

use crate::brush::Brush;
use crate::easel::Easel;
use crate::picture::{Picture, Region, View};
use crate::{Lens, redaction};

/// The picture below the marks. Parts of it are only asked for when a mark needs to know what is there.
pub trait Ground {
    /// BGRA, premultiplied. Nothing when it cannot be read.
    fn part(&self, region: Region) -> Option<Picture>;
}

/// The letters of a text that is being typed, which the document does not know yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    pub id: u64,
    pub text: String,
}

/// The finished pixels of a redaction.
struct Cover {
    id: u64,
    revision: u64,
    area: MarkArea,
    region: Option<Region>,
    picture: Option<Picture>,
}

struct Seen {
    id: u64,
    revision: u64,
    area: MarkArea,
    lenses: Vec<Lens>,
}

struct SeenVeil {
    revision: u64,
    opacity: f64,
    holes: MarkArea,
}

pub struct Stage {
    /// Of the picture, in pixels.
    size: (usize, usize),
    /// How the picture lies in the document.
    view: View,
    covers: Vec<Cover>,
    seen: Vec<Seen>,
    veil: Option<SeenVeil>,
    draft: Option<Draft>,
}

impl fmt::Debug for Stage {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Stage")
            .field("size", &self.size)
            .field("marks", &self.seen.len())
            .finish_non_exhaustive()
    }
}

fn meet(one: &MarkArea, other: &MarkArea) -> bool {
    one.x < other.x + other.width
        && other.x < one.x + one.width
        && one.y < other.y + other.height
        && other.y < one.y + one.height
}

/// The box around all points of a path.
fn around(path: &MarkPath) -> MarkArea {
    let points = path.steps.iter().flat_map(|step| match *step {
        MarkStep::Move { to } | MarkStep::Line { to } => vec![to],
        MarkStep::Curve { control1, control2, to } => vec![control1, control2, to],
        MarkStep::Close => Vec::new(),
    });
    let (mut low, mut high) = ((f64::MAX, f64::MAX), (f64::MIN, f64::MIN));
    for point in points {
        low = (low.0.min(point.x), low.1.min(point.y));
        high = (high.0.max(point.x), high.1.max(point.y));
    }
    if low.0 > high.0 {
        return MarkArea { x: 0.0, y: 0.0, width: 0.0, height: 0.0 };
    }
    // Edges are soft, so they reach into the next pixel.
    MarkArea { x: low.0 - 1.0, y: low.1 - 1.0, width: high.0 - low.0 + 2.0, height: high.1 - low.1 + 2.0 }
}

impl Stage {
    pub fn new(size: (usize, usize), view: View) -> Self {
        Self { size, view, covers: Vec::new(), seen: Vec::new(), veil: None, draft: None }
    }

    /// Finds out what has changed, and returns the parts of the picture that have to be painted again.
    pub fn update(
        &mut self,
        document: &mut MarkDocument,
        draft: Option<Draft>,
        ground: &(impl Ground + ?Sized),
    ) -> Vec<Region> {
        let (marks, veil) = (document.marks(), document.veil());
        let mut dirty = self.cover(&marks, ground);
        let uncovered = dirty.clone();

        let mut seen = Vec::new();
        for mark in marks.iter().filter(|mark| mark.level != MarkLevel::Redaction) {
            let known = self.seen.iter().position(|known| known.id == mark.id).map(|at| self.seen.swap_remove(at));
            if let Some(known) = known {
                let sees = |lens: &Lens| uncovered.iter().any(|changed| meet(changed, &lens.from));
                if known.revision == mark.revision && !known.lenses.iter().any(sees) {
                    seen.push(known);
                    continue;
                }
                dirty.push(known.area);
            }
            dirty.push(mark.area);
            seen.push(Seen {
                id: mark.id,
                revision: mark.revision,
                area: mark.area,
                lenses: self.lenses(mark, ground),
            });
        }
        // What is left is gone.
        dirty.extend(self.seen.drain(..).map(|known| known.area));
        self.seen = seen;

        if self.draft != draft {
            let typed = [&self.draft, &draft].into_iter().flatten().map(|draft| draft.id);
            let areas = typed.filter_map(|id| self.seen.iter().find(|known| known.id == id).map(|known| known.area));
            dirty.extend(areas);
            self.draft = draft;
        }

        let veil =
            veil.map(|veil| SeenVeil { revision: veil.revision, opacity: veil.opacity, holes: around(&veil.holes) });
        match (&self.veil, &veil) {
            (Some(before), Some(now)) if before.revision == now.revision => {}
            (Some(before), Some(now)) if before.opacity == now.opacity => dirty.extend([before.holes, now.holes]),
            (None, None) => {}
            _ => dirty.push(Region { left: 0, top: 0, width: self.size.0, height: self.size.1 }.area(&self.view)),
        }
        self.veil = veil;
        self.regions(&dirty)
    }

    /// Paints everything that belongs above the picture, which the target shows already. `view` says which part of the
    /// document the target shows, and `area` is that part.
    pub fn paint(
        &self,
        easel: &Easel,
        context: &ID2D1DeviceContext,
        document: &mut MarkDocument,
        view: View,
        area: &MarkArea,
    ) -> Result<()> {
        let (marks, veil) = (document.marks(), document.veil());
        let brush = |lenses| Brush::new(easel, context, view, lenses);
        for cover in self.covers.iter().filter(|cover| meet(&cover.area, area)) {
            if let (Some(region), Some(picture)) = (&cover.region, &cover.picture) {
                brush(&[]).lay(picture, &region.area(&self.view))?;
            }
        }
        let paint = |level: MarkLevel| {
            marks.iter().filter(|mark| mark.level == level && meet(&mark.area, area)).try_for_each(|mark| {
                let lenses = self.seen.iter().find(|known| known.id == mark.id).map_or(&[][..], |known| &known.lenses);
                match &self.draft {
                    Some(draft) if draft.id == mark.id => brush(lenses).paint(&drafted(&mark.commands, &draft.text)),
                    _ => brush(lenses).paint(&mark.commands),
                }
            })
        };
        paint(MarkLevel::Highlight)?;
        if let Some(veil) = &veil {
            brush(&[]).darken(veil)?;
        }
        paint(MarkLevel::Normal)
    }

    /// Where a region of the picture is in the document.
    pub fn area(&self, region: &Region) -> MarkArea {
        region.area(&self.view)
    }

    pub fn view(&self, region: &Region) -> View {
        region.view(&self.view)
    }

    /// Covers everything anew from the first change on, because each one covers what those before it have left. Returns the
    /// places where something is different now.
    fn cover(&mut self, marks: &[MarkPicture], ground: &(impl Ground + ?Sized)) -> Vec<MarkArea> {
        let wanted: Vec<&MarkPicture> = marks.iter().filter(|mark| mark.level == MarkLevel::Redaction).collect();
        let is_same = |(known, mark): &(&Cover, &&MarkPicture)| known.id == mark.id && known.revision == mark.revision;
        let same = self.covers.iter().zip(&wanted).take_while(is_same).count();
        let mut changed: Vec<MarkArea> = self.covers.drain(same..).map(|cover| cover.area).collect();
        for mark in &wanted[same..] {
            changed.push(mark.area);
            let (mut region, mut picture) = (None, None);
            if let Some(&MarkCommand::Redact { area, mode, strength, seed, color }) = mark.commands.first() {
                region = Region::of(&area, &self.view, self.size);
                picture = region.and_then(|region| self.covered(region, ground));
                if let Some(picture) = &mut picture {
                    picture.redact(picture.whole(), redaction(mode, strength, seed, color, self.view.scale));
                }
            }
            self.covers.push(Cover { id: mark.id, revision: mark.revision, area: mark.area, region, picture });
        }
        changed
    }

    /// A part of the picture with everything covered that is to be covered.
    fn covered(&self, region: Region, ground: &(impl Ground + ?Sized)) -> Option<Picture> {
        let mut picture = ground.part(region)?;
        for cover in &self.covers {
            if let (Some(place), Some(pixels)) = (&cover.region, &cover.picture) {
                picture.take_over(&region, pixels, place);
            }
        }
        Some(picture)
    }

    fn lenses(&self, mark: &MarkPicture, ground: &(impl Ground + ?Sized)) -> Vec<Lens> {
        let lens = |command: &MarkCommand| {
            let MarkCommand::Magnify { from, .. } = command else { return None };
            let region = Region::of(from, &self.view, self.size)?;
            Some(Lens { from: *from, seen: region.area(&self.view), picture: self.covered(region, ground)? })
        };
        mark.commands.iter().filter_map(lens).collect()
    }

    /// Parts that touch each other become one.
    fn regions(&self, dirty: &[MarkArea]) -> Vec<Region> {
        let mut regions: Vec<Region> = Vec::new();
        for mut region in dirty.iter().filter_map(|area| Region::of(area, &self.view, self.size)) {
            while let Some(at) = regions.iter().position(|known| known.shared_with(&region).is_some()) {
                region = region.with(&regions.swap_remove(at));
            }
            regions.push(region);
        }
        regions
    }
}

/// The same commands with the letters that are being typed.
fn drafted(commands: &[MarkCommand], letters: &str) -> Vec<MarkCommand> {
    let with_letters = |command: &MarkCommand| match command {
        MarkCommand::Text { area, size, color, alignment, shadow, .. } => MarkCommand::Text {
            area: *area,
            text: letters.to_owned(),
            size: *size,
            color: *color,
            alignment: *alignment,
            shadow: *shadow,
        },
        other => other.clone(),
    };
    commands.iter().map(with_letters).collect()
}
