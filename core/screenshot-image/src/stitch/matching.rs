//! Finds out how far a page has moved between two pictures of it.
//!
//! Only marks that are new at their places call for an explanation. Whatever stands still, such as a header or a side
//! bar, has none of them. The right movement explains nearly all of them: the same marks were there before, just that
//! much further on. In a table or a listing others explain many of them as well, but they fail at the marks that tell
//! the rows apart. So a movement counts only if every other one clearly fails more often.

use std::cmp::Reverse;
use std::ops::Range;

use super::marks::{Mark, Marks};

/// The least that has to be explained: marks, and lines that have some. A line between two rows of a table is nothing
/// to rely on.
const EVIDENCE: u32 = 12;
const LINES: usize = 6;

/// How often a movement has to fail to be ruled out by another one. In each band only what goes beyond a multiple of
/// the other's failures counts, because a video fails for both of them.
const MARGIN: u32 = 12;
const TOLERANCE: u32 = 4;

/// Marks that are looked for in every place to find the movements worth a closer look, how many comparisons this may
/// take, and how many of these movements there are at most.
const PROBES: usize = 4096;
const COMPARISONS: usize = 1 << 26;
const CANDIDATES: usize = 128;

/// Lengths in pixels that depend on the size of the pictures.
#[derive(Debug, Clone, Copy)]
pub(super) struct Limits {
    /// The least two pictures have to have in common.
    pub overlap: usize,
    /// The height of the tiles that are judged one by one.
    pub tile: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Movement {
    Still,
    /// Positive toward the end of the page.
    By(isize),
    Unknown,
}

/// How far the page has moved from one picture to the next.
pub(super) fn movement<M: Mark>(before: &Marks<M>, now: &Marks<M>, limits: &Limits) -> Movement {
    let everything = 0..now.lines();
    let (before, now) = (before.bands(&everything), now.bands(&everything));
    let (fresh, gone) = (changes(&now, &before), changes(&before, &now));
    if fresh.iter().chain(&gone).flatten().filter(|mark| mark.is_there()).count() < EVIDENCE as usize {
        return Movement::Still;
    }
    let lines = changed_lines(&fresh, &gone);
    let band = |index: usize| Band {
        picture: &now[index][lines.clone()],
        reference: &before[index][lines.clone()],
        fresh: &fresh[index][lines.clone()],
        gone: &gone[index][lines.clone()],
    };
    let bands = (0..now.len()).map(band).collect();
    let comparison = Comparison { bands, lines: lines.len(), length: lines.len(), limits: *limits };

    let pairs = || before.iter().copied().zip(now.iter().copied());
    if let Some(verdict) = comparison.find() {
        let moving = pairs().zip(&verdict.scores).filter(|(_, score)| score.right > 0).map(|(pair, _)| pair);
        // Something may also move about on a page that stands still.
        if !is_still(moving, limits.tile) {
            return Movement::By(verdict.movement);
        }
    }
    if is_still(pairs(), limits.tile) { Movement::Still } else { Movement::Unknown }
}

/// Where a picture begins in the long image, which may be before its beginning. Goes by what is new since the last
/// picture that had its place, and by the lines of a picture that are known to scroll.
pub(super) fn place(
    image: &[Vec<u32>],
    last: &Marks,
    now: &Marks,
    moving: &Range<usize>,
    limits: &Limits,
) -> Option<isize> {
    let after = now.lines() - moving.end;
    let (last, now) = (last.bands(moving), now.bands(moving));
    let fresh = changes(&now, &last);
    // The image begins and ends like a picture, with parts that do not scroll.
    let scrolling = moving.start..image[0].len() - after;
    let band = |index: usize| {
        let reference = &image[index][scrolling.clone()];
        Band { picture: now[index], reference, fresh: &fresh[index], gone: reference }
    };
    let bands = (0..now.len()).map(band).collect();
    let comparison = Comparison { bands, lines: moving.len(), length: scrolling.len(), limits: *limits };
    comparison.find().map(|verdict| verdict.movement)
}

/// What two pictures of a page have in common after it has moved on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Seam {
    /// The lines of the new picture that both of them have, with nothing on top of the page.
    pub shared: Range<usize>,
    /// The lines of a picture between the parts at its start and its end that do not scroll.
    pub moving: Range<usize>,
}

impl Seam {
    pub(super) fn new<M: Mark>(before: &Marks<M>, now: &Marks<M>, movement: usize, limits: &Limits) -> Self {
        let lines = now.lines();
        let (side_bars, page): (Vec<_>, Vec<_>) =
            common(before, now, movement).partition(|band| contradicts(*band, limits.tile));
        let shared = agreement(if page.is_empty() { &side_bars } else { &page });
        // Whatever reaches further in is something else.
        let depth = lines / 4;
        let start = if shared.start <= depth { shared.start.max(1) } else { 1 };
        let end = if shared.end + movement >= lines - depth { shared.end + movement } else { lines };
        Self { shared, moving: start..end }
    }
}

/// The lines of each band that two pictures have in common after a movement.
fn common<'a, M: Mark>(
    before: &'a Marks<M>,
    now: &'a Marks<M>,
    movement: usize,
) -> impl Iterator<Item = (&'a [M], &'a [M])> {
    let lines = now.lines();
    before.bands(&(movement..lines)).into_iter().zip(now.bands(&(0..lines - movement)))
}

/// Which bands have moved with the page.
pub(super) fn scrolling<M: Mark>(before: &Marks<M>, now: &Marks<M>, movement: usize, limits: &Limits) -> Vec<bool> {
    common(before, now, movement).map(|band| !contradicts(band, limits.tile)).collect()
}

/// Whether nothing at all has happened to some lines of a page, in the bands that scroll.
pub(super) fn is_in_place<M: Mark>(before: &Marks<M>, now: &Marks<M>, lines: &Range<usize>, scrolls: &[bool]) -> bool {
    has_moved(before, now, lines, 0, scrolls)
}

/// Whether a picture was taken before all of a page was painted. `shared` are the lines that have moved by `movement`, and
/// then everything right below them has moved less far. A footer begins later, after the lines that are new on the page.
pub(super) fn is_half_painted<M: Mark>(
    before: &Marks<M>,
    now: &Marks<M>,
    shared: &Range<usize>,
    movement: usize,
    scrolls: &[bool],
    tile: usize,
) -> bool {
    // When most of a page is old, all of it looks like a side bar.
    let all = vec![true; scrolls.len()];
    // The last lines of the picture before may be old as well. So few of them do no harm.
    let last = now.lines().saturating_sub(tile);
    let is_contradicted = shared.end + movement < now.lines();
    (0..movement).any(|less| {
        let end = last.saturating_sub(less);
        // Among the lines that are new, a few may be the same as others for any reason.
        let start = if is_contradicted { shared.end + 1 } else { (shared.end + 1).max(end.saturating_sub(tile)) };
        let is_enough = is_contradicted || start + tile <= end;
        is_enough && [scrolls, &all].into_iter().any(|bands| has_moved(before, now, &(start..end), less, bands))
    })
}

/// Whether some lines were so many lines further on in the picture before, in all bands that scroll. There has to be
/// enough on them: empty paper looks the same wherever it is.
fn has_moved<M: Mark>(
    before: &Marks<M>,
    now: &Marks<M>,
    lines: &Range<usize>,
    movement: usize,
    scrolls: &[bool],
) -> bool {
    if lines.end < lines.start + LINES {
        return false;
    }
    let others = before.bands(&(lines.start + movement..lines.end + movement)).into_iter();
    let pairs = others.zip(now.bands(lines)).zip(scrolls).filter(|(_, scrolls)| **scrolls);
    let bands: Vec<(&[M], &[M])> = pairs.map(|(pair, _)| pair).collect();
    let are_alike = |(before, now): &(&[M], &[M])| before.iter().zip(*now).all(|(before, now)| before.is_like(*now));
    let marks = |line: usize| bands.iter().filter(|(_, now)| now[line].is_there()).count();
    let counts = || (0..lines.len()).map(marks).filter(|count| *count > 0);
    bands.iter().all(are_alike) && counts().sum::<usize>() >= EVIDENCE as usize && counts().take(LINES).count() == LINES
}

/// Whether two pictures of a band contradict each other nearly everywhere, tile by tile, when they are laid on each
/// other after a movement. That is how a side bar looks that does not move with the page.
fn contradicts<M: Mark>((before, now): (&[M], &[M]), tile: usize) -> bool {
    let (mut bad, mut all) = (0, 0);
    for (before, now) in before.chunks(tile).zip(now.chunks(tile)) {
        let pairs = || before.iter().zip(now);
        let agreeing = pairs().filter(|(before, now)| before.is_like(**now) && now.is_there()).count();
        let contradicting = pairs().filter(|(before, now)| !before.is_like(**now)).count();
        bad += usize::from(contradicting > agreeing);
        all += usize::from(contradicting + agreeing > 0);
    }
    4 * bad > 3 * all
}

/// The best stretch between lines at which the two pictures contradict each other more than they agree: the one with
/// the most marks. A header of the new picture lies before it, and a footer of the other one behind it.
fn agreement<M: Mark>(bands: &[(&[M], &[M])]) -> Range<usize> {
    let mut balance = vec![(0, 0); bands[0].1.len()];
    for (before, now) in bands {
        for ((agreeing, contradicting), (before, now)) in balance.iter_mut().zip(before.iter().zip(*now)) {
            *agreeing += usize::from(before.is_like(*now) && now.is_there());
            *contradicting += usize::from(!before.is_like(*now));
        }
    }
    let (mut best, mut most) = (0..0, 0);
    let (mut start, mut agreeing_so_far) = (0, 0);
    // One more line ends the last stretch.
    for (line, (agreeing, contradicting)) in balance.into_iter().chain([(0, 1)]).enumerate() {
        if contradicting <= agreeing {
            agreeing_so_far += agreeing;
            continue;
        }
        if agreeing_so_far > most {
            (best, most) = (start..line, agreeing_so_far);
        }
        (start, agreeing_so_far) = (line + 1, 0);
    }
    best
}

/// The marks of each band that are not at the same places in another picture, none in between.
fn changes<M: Mark>(marks: &[&[M]], others: &[&[M]]) -> Vec<Vec<M>> {
    let compare = |(marks, others): (&&[M], &&[M])| {
        let is_new = |(mark, other): (&M, &M)| if mark.is_like(*other) { M::default() } else { *mark };
        marks.iter().zip(*others).map(is_new).collect()
    };
    marks.iter().zip(others).map(compare).collect()
}

/// The lines between the first and the last change. What lies beyond them does not scroll, or it is empty. A quarter of
/// the bands may disagree, because a header may have something in it that moves. Something has to have changed.
fn changed_lines<M: Mark>(fresh: &[Vec<M>], gone: &[Vec<M>]) -> Range<usize> {
    let (mut starts, mut ends) = (Vec::new(), Vec::new());
    for (fresh, gone) in fresh.iter().zip(gone) {
        let has_changed = |(fresh, gone): (&M, &M)| fresh.is_there() || gone.is_there();
        let changes = || fresh.iter().zip(gone);
        // The edge of the header itself changes with the line of the page next to it.
        starts.extend(changes().position(has_changed).map(|line| line + 1));
        ends.extend(changes().rposition(has_changed));
    }
    starts.sort_unstable();
    ends.sort_unstable_by_key(|&line| Reverse(line));
    let start = starts[starts.len() / 4];
    start..ends[ends.len() / 4].max(start)
}

/// Whether at least half of everything is as it was, tile by tile. Empty paper does not count.
fn is_still<'a, M: Mark + 'a>(bands: impl Iterator<Item = (&'a [M], &'a [M])>, tile: usize) -> bool {
    let (mut same, mut all) = (0, 0);
    for (before, now) in bands {
        for (before, now) in before.chunks(tile).zip(now.chunks(tile)) {
            if before.iter().chain(now).any(|mark| mark.is_there()) {
                all += 1;
                same += usize::from(before.iter().zip(now).all(|(before, now)| before.is_like(*now)));
            }
        }
    }
    2 * same >= all
}

/// One band of what is compared.
struct Band<'a, M> {
    picture: &'a [M],
    reference: &'a [M],
    /// Marks of the picture that call for an explanation.
    fresh: &'a [M],
    /// Marks of the reference that should be somewhere else in the picture.
    gone: &'a [M],
}

/// Marks that a movement explains, and those at which it fails.
#[derive(Debug, Clone, Copy, Default)]
struct Score {
    right: u32,
    wrong: u32,
}

impl<M: Mark> Band<'_, M> {
    /// How a movement does on some lines of the picture.
    fn score(&self, lines: Range<usize>, movement: isize) -> Score {
        let others = lines.start.saturating_add_signed(movement)..lines.end.saturating_add_signed(movement);
        let mut score = Score::default();
        for (mark, other) in self.fresh[lines.clone()].iter().zip(&self.reference[others.clone()]) {
            score.right += u32::from(mark.is_there() & mark.is_like(*other));
            score.wrong += u32::from(mark.is_there() & !mark.is_like(*other));
        }
        for (mark, other) in self.gone[others].iter().zip(&self.picture[lines]) {
            score.wrong += u32::from(mark.is_there() & !mark.is_like(*other));
        }
        score
    }
}

/// What speaks for a movement and against it.
#[derive(Debug, Clone)]
struct Verdict {
    movement: isize,
    /// Marks that it explains in all bands.
    evidence: u32,
    /// For each band.
    scores: Vec<Score>,
}

impl Verdict {
    /// Whether this may be the right movement just as well as the other one.
    fn rivals(&self, other: &Self) -> bool {
        if self.movement == other.movement || 2 * self.evidence < other.evidence {
            return false;
        }
        let pairs = self.scores.iter().zip(&other.scores);
        let excess: u32 = pairs.map(|(own, other)| own.wrong.saturating_sub(TOLERANCE * other.wrong)).sum();
        excess < MARGIN
    }
}

struct Comparison<'a, M> {
    bands: Vec<Band<'a, M>>,
    /// Lines of the picture and of the reference.
    lines: usize,
    length: usize,
    limits: Limits,
}

impl<M: Mark> Comparison<'_, M> {
    /// The only movement that explains what is new, if there is one.
    fn find(&self) -> Option<Verdict> {
        let mut verdicts: Vec<Verdict> = self.candidates().into_iter().map(|movement| self.judge(movement)).collect();
        verdicts.sort_by_key(|verdict| Reverse(verdict.evidence));
        let best = verdicts.iter().find(|best| !verdicts.iter().any(|other| other.rivals(best)))?;
        self.is_convincing(best).then(|| best.clone())
    }

    /// The lines of the picture that lie on the reference after a movement.
    fn common(&self, movement: isize) -> Range<usize> {
        let start = (-movement).clamp(0, self.lines as isize);
        let end = (self.length as isize - movement).clamp(start, self.lines as isize);
        start as usize..end as usize
    }

    /// The movements that explain a good part of the marks, going by a sample of them.
    fn candidates(&self) -> Vec<isize> {
        if self.lines < self.limits.overlap || self.length < self.limits.overlap {
            return Vec::new();
        }
        let marks = || {
            self.bands.iter().flat_map(|band| {
                let marks = band.fresh.iter().enumerate().filter(|(_, mark)| mark.is_there());
                marks.map(move |(line, mark)| (band.reference, line, *mark))
            })
        };
        let step = marks().count().div_ceil(PROBES.min(COMPARISONS / self.length)).max(1);
        // The movement by -lines comes first.
        let mut hits = vec![0_u32; self.lines + self.length];
        let mut changes = vec![0_i32; self.lines + self.length + 1];
        for (reference, line, mark) in marks().step_by(step) {
            let first = self.lines - line;
            for (hits, other) in hits[first..][..self.length].iter_mut().zip(reference) {
                *hits += u32::from(other.is_like(mark));
            }
            changes[first] += 1;
            changes[first + self.length] -= 1;
        }

        let mut within_reach = 0;
        let mut shares: Vec<(f32, isize)> = Vec::new();
        for (index, (hits, change)) in hits.into_iter().zip(changes).enumerate() {
            within_reach += change;
            let movement = index as isize - self.lines as isize;
            if hits as usize * step >= EVIDENCE as usize && self.common(movement).len() >= self.limits.overlap {
                shares.push((hits as f32 / within_reach as f32, movement));
            }
        }
        shares.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
        let least = shares.first().map_or(0.0, |(best, _)| best / 4.0);
        let close = shares.into_iter().take(CANDIDATES).take_while(|(share, _)| *share >= least);
        close.map(|(_, movement)| movement).collect()
    }

    fn judge(&self, movement: isize) -> Verdict {
        let lines = self.common(movement);
        let scores: Vec<Score> = self.bands.iter().map(|band| band.score(lines.clone(), movement)).collect();
        Verdict { movement, evidence: scores.iter().map(|score| score.right).sum(), scores }
    }

    /// Whether the movement explains enough, and a good part of the picture. The rest of it may be a video or anything
    /// else with a life of its own.
    fn is_convincing(&self, verdict: &Verdict) -> bool {
        let (movement, lines) = (verdict.movement, self.common(verdict.movement));
        let explains = |line: &usize| self.bands.iter().any(|band| band.score(*line..*line + 1, movement).right > 0);
        if verdict.evidence < EVIDENCE || lines.clone().filter(explains).take(LINES).count() < LINES {
            return false;
        }
        let (mut good, mut all) = (0, 0);
        // A band in which nothing moves has nothing to say.
        for (band, _) in self.bands.iter().zip(&verdict.scores).filter(|(_, score)| score.right > 0) {
            for start in lines.clone().step_by(self.limits.tile) {
                let Score { right, wrong } = band.score(start..lines.end.min(start + self.limits.tile), movement);
                all += usize::from(right + wrong > 0);
                good += usize::from(right > wrong);
            }
        }
        3 * good >= all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIMITS: Limits = Limits { overlap: 20, tile: 10 };

    /// The marks of a page in which every other line has one, all of them different.
    fn page(line: usize, band: u32) -> u32 {
        if line.is_multiple_of(2) { (line as u32 * 7919 + band * 104_729) | 1 } else { 0 }
    }

    /// A picture of 100 lines in two bands. `cover` replaces marks of the page.
    fn picture(position: usize, cover: impl Fn(usize, u32) -> Option<u32>) -> Marks {
        let mark = |line: usize, band: u32| if line == 0 { 0 } else { page(position + line, band) };
        let bands = [0, 1].map(|band| {
            (0..100).map(|line| cover(line, band).unwrap_or_else(|| mark(line, band))).collect::<Vec<u32>>()
        });
        Marks::from_bands(&bands)
    }

    fn plain(position: usize) -> Marks {
        picture(position, |_, _| None)
    }

    #[test]
    fn finds_movements_in_both_directions() {
        for (from, to) in [(200, 201), (200, 246), (200, 275), (200, 199), (200, 130)] {
            let expected = Movement::By(to as isize - from as isize);
            assert_eq!(movement(&plain(from), &plain(to), &LIMITS), expected);
        }
        assert_eq!(movement(&plain(200), &plain(200), &LIMITS), Movement::Still);
        assert_eq!(movement(&plain(200), &plain(290), &LIMITS), Movement::Unknown);
    }

    #[test]
    fn something_that_moves_on_a_still_page_is_no_movement() {
        // A box of 30 lines with marks of its own.
        let with_box = |top: usize| {
            picture(200, move |line, band| (top..top + 30).contains(&line).then(|| page(900 + line - top, band)))
        };
        assert_eq!(movement(&with_box(30), &with_box(36), &LIMITS), Movement::Still);
    }

    #[test]
    fn finds_a_picture_in_the_long_image() {
        let image: Vec<Vec<u32>> = (0..2).map(|band| (0..700).map(|line| page(line, band)).collect()).collect();
        let find = |position: usize| place(&image, &plain(1500), &plain(position), &(1..100), &LIMITS);
        assert_eq!(find(0), Some(0));
        assert_eq!(find(333), Some(333));
        assert_eq!(find(660), Some(660), "it goes on beyond the end");
        assert_eq!(find(800), None);
    }

    #[test]
    fn recognizes_what_does_not_scroll() {
        let fixed = |line: usize, band: u32| match line {
            1..11 | 90..100 => Some(if line.is_multiple_of(3) { line as u32 + band + 7 } else { 0 }),
            _ => None,
        };
        let seam = Seam::new(&picture(200, fixed), &picture(230, fixed), 30, &LIMITS);
        // The page ends with line 89 of the first picture, which is line 59 of the second one.
        assert_eq!(seam, Seam { shared: 11..60, moving: 11..90 });
    }

    #[test]
    fn a_side_bar_is_neither_header_nor_footer() {
        let side = |line: usize, band: u32| (band == 0 && line > 0).then_some(line as u32 * 31 + 5);
        let seam = Seam::new(&picture(200, side), &picture(230, side), 30, &LIMITS);
        assert_eq!(seam, Seam { shared: 1..70, moving: 1..100 });
    }

    #[test]
    fn a_header_that_appears_is_not_shared() {
        let header = |line: usize, band: u32| (1..15).contains(&line).then_some(line as u32 * 13 + band);
        let seam = Seam::new(&plain(200), &picture(230, header), 30, &LIMITS);
        assert_eq!(seam, Seam { shared: 15..70, moving: 15..100 });
    }
}
