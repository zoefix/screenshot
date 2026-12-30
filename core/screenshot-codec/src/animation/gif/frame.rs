//! Frames, and how they are written.

use std::ops::Range;

use super::lzw;
use crate::EncodeError;
use crate::animation::area::{Area, Bounds};
use crate::animation::colors::{Drawing, Found, Palette, Rgb, STAYS};
use crate::animation::queue::Raw;

/// Runs of the same color that are worth a dictionary of their own, and the most parts a frame is compressed in.
const RUNS: usize = 1 << 16;
const PARTS: usize = 6;

/// Pixels between two changes that are worth another frame at least.
const GAP: usize = 4096;

/// Where the time is in the bytes of a frame.
const DELAY: Range<usize> = 4..6;

/// How a frame leaves its area.
const KEEP: u8 = 1;
const CLEAR: u8 = 2;

pub(super) struct Frame {
    area: Area,
    /// See `Drawing`.
    cells: Vec<u16>,
    /// A palette of its own. Without one it uses that at the beginning of the file.
    colors: Option<Vec<Rgb>>,
    /// The index after the last color of its palette.
    transparent: u8,
    disposal: u8,
    /// About how many runs of the same color there are.
    runs: usize,
}

impl Frame {
    /// The part `drawn` of a drawing of `area`. With `is_local` the frame gets a palette of its own.
    pub(super) fn new(drawing: Drawing, area: Area, drawn: Area, palette: &Palette, is_local: bool) -> Self {
        let Drawing { cells, found: Found { colors: needed, runs, .. } } = drawing;
        let mut cells = if drawn == area { cells } else { cut(&cells, area, drawn) };
        let (colors, transparent) = if is_local {
            let colors = needed_colors(&mut cells, &needed, palette);
            let transparent = colors.len() as u8;
            (Some(colors), transparent)
        } else {
            (None, palette.transparent())
        };
        Self { area: drawn, cells, colors, transparent, disposal: KEEP, runs }
    }

    /// A frame that changes nothing, and only takes time.
    pub(super) fn still(palette: &Palette) -> Self {
        Self { disposal: KEEP, ..Self::eraser(Area::whole(1, 1), palette) }
    }

    /// A frame that changes nothing itself, but clears its area when its time is over.
    pub(super) fn eraser(area: Area, palette: &Palette) -> Self {
        let transparent = palette.transparent();
        let cells = vec![u16::from(transparent); area.size()];
        Self { area, cells, colors: None, transparent, disposal: CLEAR, runs: 1 }
    }

    /// Two frames for two changes that are far apart, if that takes less room than what lies between them.
    pub(super) fn divided(self) -> Result<[Self; 2], Self> {
        let Some([one, other]) = self.distant_parts() else { return Err(self) };
        let part = |area: Area| Self {
            area,
            cells: cut(&self.cells, self.area, area),
            colors: self.colors.clone(),
            runs: self.runs / 2,
            ..self
        };
        Ok([part(one), part(other)])
    }

    /// The smallest areas around the changes on both sides of the widest gap.
    fn distant_parts(&self) -> Option<[Area; 2]> {
        let Area { width, height, .. } = self.area;
        // A run of n pixels takes about as many bytes as the square root of 3 n.
        let price = 20 + self.colors.as_ref().map_or(0, |colors| table_size(colors.len()));
        let worthwhile = GAP.max(price * price);
        if self.cells.len() < worthwhile {
            return None;
        }
        let (mut rows, mut columns) = (vec![false; height], vec![false; width]);
        for (row, is_used) in self.cells.chunks_exact(width).zip(&mut rows) {
            for (cell, column) in row.iter().zip(&mut columns) {
                let changes = self.changes(*cell);
                *is_used |= changes;
                *column |= changes;
            }
        }
        let above_and_below = gap(&rows).map(|gap| [(0..gap.start, 0..width), (gap.end..height, 0..width)]);
        let left_and_right = gap(&columns).map(|gap| [(0..height, 0..gap.start), (0..height, gap.end..width)]);
        let pairs = [above_and_below, left_and_right].into_iter().flatten();
        let areas = pairs.filter_map(|[one, other]| Some([self.changed(one)?, self.changed(other)?]));
        let best = areas.min_by_key(|[one, other]| one.size() + other.size())?;
        (best[0].size() + best[1].size() + worthwhile <= self.cells.len()).then_some(best)
    }

    /// The smallest area around the changes in some rows and columns of the frame.
    fn changed(&self, (rows, columns): (Range<usize>, Range<usize>)) -> Option<Area> {
        let mut bounds = Bounds::NOTHING;
        for y in rows {
            let row = &self.cells[y * self.area.width..][columns.clone()];
            let first = row.iter().position(|cell| self.changes(*cell));
            let last = row.iter().rposition(|cell| self.changes(*cell));
            if let (Some(first), Some(last)) = (first, last) {
                let start = self.area.x + columns.start;
                bounds.add(self.area.y + y, start + first..start + last + 1);
            }
        }
        bounds.area()
    }

    fn changes(&self, cell: u16) -> bool {
        cell < STAYS && cell != u16::from(self.transparent)
    }
}

impl Raw for Frame {
    fn size(&self) -> usize {
        self.cells.len()
    }

    fn compress(self) -> Result<Vec<u8>, EncodeError> {
        let Self { area, cells, colors, transparent, disposal, runs } = self;
        let table_bits = table_bits(usize::from(transparent));
        let bits = table_bits.max(2);
        let data = lzw::compress(&cells, transparent, bits, (runs / RUNS).clamp(1, PARTS));
        drop(cells);

        let mut frame = Vec::with_capacity(data.len() + data.len() / 255 + 800);
        // The control block: how the frame ends, that there is a transparent color, room for the time, and the color.
        frame.extend_from_slice(&[0x21, 0xF9, 4, (disposal << 2) | 1, 0, 0, transparent, 0]);
        frame.push(0x2C);
        for value in [area.x, area.y, area.width, area.height] {
            frame.extend_from_slice(&(value as u16).to_le_bytes());
        }
        match colors {
            Some(colors) => {
                frame.push(0x80 | (table_bits - 1) as u8);
                write_table(&mut frame, &colors);
            }
            None => frame.push(0),
        }
        frame.push(bits as u8);
        for block in data.chunks(255) {
            frame.push(block.len() as u8);
            frame.extend_from_slice(block);
        }
        frame.push(0);
        Ok(frame)
    }
}

/// Everything before the first frame: the size, the palette, and that the animation never ends.
pub(super) fn header(width: usize, height: usize, palette: &Palette) -> Vec<u8> {
    let mut header = b"GIF89a".to_vec();
    header.extend_from_slice(&(width as u16).to_le_bytes());
    header.extend_from_slice(&(height as u16).to_le_bytes());
    // There is a palette, its colors have 8 bits per channel, there is no background, and the pixels are square.
    header.extend_from_slice(&[0xF0 | (table_bits(palette.colors().len()) - 1) as u8, 0, 0]);
    write_table(&mut header, palette.colors());
    header.extend_from_slice(b"\x21\xFF\x0BNETSCAPE2.0\x03\x01\0\0\0");
    header
}

/// The end of the file.
pub(super) const TRAILER: [u8; 1] = [0x3B];

/// Sets the time of a finished frame, in hundredths of a second.
pub(super) fn set_delay(frame: &mut [u8], delay: u16) {
    frame[DELAY].copy_from_slice(&delay.to_le_bytes());
}

/// The bits of an index in a table with some colors and the transparent one.
fn table_bits(colors: usize) -> u32 {
    (colors + 1).next_power_of_two().trailing_zeros().max(1)
}

/// The bytes of a table with some colors and the transparent one.
fn table_size(colors: usize) -> usize {
    3 << table_bits(colors)
}

/// The rest of the table is black.
fn write_table(file: &mut Vec<u8>, colors: &[Rgb]) {
    let end = file.len() + table_size(colors.len());
    file.extend_from_slice(colors.as_flattened());
    file.resize(end, 0);
}

/// Leaves out the colors that no pixel needs, if that makes the table smaller.
fn needed_colors(cells: &mut [u16], needed: &[bool; 256], palette: &Palette) -> Vec<Rgb> {
    let all = palette.colors();
    let count = needed.iter().filter(|is_needed| **is_needed).count();
    if table_bits(count) == table_bits(all.len()) {
        return all.to_vec();
    }
    let transparent = count as u16;
    let mut places = [transparent; 256];
    let places_needed = places.iter_mut().zip(needed).filter(|(_, is_needed)| **is_needed);
    for ((place, _), new) in places_needed.zip(0..) {
        *place = new;
    }
    for cell in cells {
        let place = places[usize::from(*cell as u8)];
        // A pixel that stays may have a color that is gone now. Then there is only one way to write it.
        *cell = if place == transparent { transparent } else { (*cell & !0xFF) | place };
    }
    all.iter().zip(needed).filter(|(_, is_needed)| **is_needed).map(|(color, _)| *color).collect()
}

/// The part `area` of the cells of a larger area.
fn cut(cells: &[u16], whole: Area, area: Area) -> Vec<u16> {
    let mut part = Vec::with_capacity(area.size());
    for row in cells.chunks_exact(whole.width).skip(area.y - whole.y).take(area.height) {
        part.extend_from_slice(&row[area.x - whole.x..][..area.width]);
    }
    part
}

/// The widest gap between things that are used.
fn gap(used: &[bool]) -> Option<Range<usize>> {
    let mut widest = 0..0;
    let mut last = used.iter().position(|is_used| *is_used)?;
    for (index, _) in used.iter().enumerate().skip(last + 1).filter(|(_, is_used)| **is_used) {
        if index - last - 1 > widest.len() {
            widest = last + 1..index;
        }
        last = index;
    }
    (!widest.is_empty()).then_some(widest)
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: u16 = 9;

    fn frame(area: Area, cells: Vec<u16>) -> Frame {
        Frame { area, cells, colors: None, transparent: NONE as u8, disposal: KEEP, runs: 1 }
    }

    #[test]
    fn finds_the_widest_gap() {
        let used = |text: &str| text.bytes().map(|byte| byte == b'x').collect::<Vec<_>>();
        assert_eq!(gap(&used("..x.xx...x..x....")), Some(6..9));
        assert_eq!(gap(&used("...xxx...")), None);
        assert_eq!(gap(&used("....")), None);
        assert_eq!(gap(&used("x.x")), Some(1..2));
    }

    #[test]
    fn divides_what_is_far_apart() {
        // Two small changes in opposite corners of a large area, and pixels with colors that stay in between.
        let area = Area { x: 100, y: 200, width: 300, height: 90 };
        let mut cells = vec![NONE; area.size()];
        cells[300 * 45 + 100..300 * 45 + 200].fill(STAYS | 3);
        for (x, y) in [(0, 0), (1, 0), (4, 6), (299, 89), (290, 80)] {
            cells[y * 300 + x] = 2;
        }
        let Ok([one, other]) = frame(area, cells).divided() else { panic!("it is worth it") };
        assert_eq!(one.area, Area { x: 100, y: 200, width: 5, height: 7 });
        assert_eq!(other.area, Area { x: 390, y: 280, width: 10, height: 10 });
        assert_eq!((one.cells.len(), one.cells[0], one.cells[2], one.cells[34]), (35, 2, NONE, 2));
        assert_eq!((other.cells.len(), other.cells[0], other.cells[99]), (100, 2, 2));
    }

    #[test]
    fn leaves_alone_what_is_close_or_belongs_together() {
        let (small, large) = (Area::whole(60, 60), Area::whole(300, 90));
        let mut corners = vec![NONE; small.size()];
        corners[0] = 1;
        corners[60 * 60 - 1] = 1;
        let full = vec![1; large.size()];
        let narrow = (0..large.size()).map(|index| if index % 300 < 5 { NONE } else { 1 }).collect();
        for (area, cells) in [(small, corners), (large, full), (large, narrow)] {
            assert_eq!(frame(area, cells).divided().err().map(|frame| frame.area), Some(area));
        }
    }

    #[test]
    fn a_palette_of_its_own_has_only_what_is_needed() {
        let palette = Palette::new((0..200).map(|index| [index, 0, 0]).collect(), 0);
        let mut needed = [false; 256];
        for index in [3, 7, 150] {
            needed[index] = true;
        }
        let mut cells = [3, 150, STAYS | 7, STAYS | 8, 200, 7, 0x300 | 3, 0x300 | 9];
        let colors = needed_colors(&mut cells, &needed, &palette);
        assert_eq!(colors, [[3, 0, 0], [7, 0, 0], [150, 0, 0]]);
        assert_eq!(cells, [0, 2, STAYS | 1, 3, 3, 1, 0x300, 3]);
        assert_eq!((table_bits(3), table_size(3)), (2, 12));

        needed[..130].fill(true);
        let mut cells = [3, STAYS | 160];
        assert_eq!(needed_colors(&mut cells, &needed, &palette).len(), 200, "the table would not get smaller");
        assert_eq!(cells, [3, STAYS | 160]);
    }

    #[test]
    fn tables_have_room_for_the_transparent_color() {
        for (colors, bits) in [(0, 1), (1, 1), (2, 2), (3, 2), (4, 3), (127, 7), (128, 8), (255, 8)] {
            assert_eq!(table_bits(colors), bits, "{colors}");
            let mut file = vec![7];
            write_table(&mut file, &vec![[1; 3]; colors]);
            assert_eq!(file.len(), 1 + (3 << bits));
        }
    }

    #[test]
    fn writes_the_blocks_of_the_format() {
        let area = Area { x: 0x102, y: 3, width: 2, height: 1 };
        let own = Frame { colors: Some(vec![[1, 2, 3], [4, 5, 6]]), transparent: 2, ..frame(area, vec![1, 2]) };
        let mut bytes = own.compress().unwrap();
        set_delay(&mut bytes, 0x304);
        let control = [0x21_u8, 0xF9, 4, 5, 4, 3, 2, 0];
        let descriptor = [0x2C_u8, 2, 1, 3, 0, 2, 0, 1, 0, 0x81];
        let table = [1_u8, 2, 3, 4, 5, 6, 0, 0, 0, 0, 0, 0];
        // Codes of 3 bits: clear, 1, 2, end.
        let data = [2_u8, 2, 0b1000_1100, 0b1010, 0];
        assert_eq!(bytes, [&control[..], &descriptor, &table, &data].concat());
    }
}
