//! The compression of GIF, made for small files.
//!
//! LZW replaces strings of pixels with codes, and learns longer strings while it goes. The usual encoders always take
//! the longest string they know, and forget all of them as soon as there is no code left. This one
//!
//! - writes pixels that can stay as they are in either way, whichever gives a longer string,
//! - takes a shorter string when the one after it gains more than that,
//! - keeps what it knows for as long as this takes fewer bits than to learn everything again.
//!
//! Any decoder can read the result.

use std::{iter, mem};

use screenshot_image::parallel;

use crate::animation::colors::{LEAVE_OUT, STAYS};

/// A code has at most 12 bits.
const MOST_BITS: u32 = 12;
const CODES: u16 = 1 << MOST_BITS;

/// Places for strings, as a power of two. A quarter of them is used at most.
const SLOT_BITS: u32 = 14;
const SLOTS: usize = 1 << SLOT_BITS;

/// Ways to write the same pixels that are followed at the same time.
const WAYS: usize = 4;

/// How many lengths of a string are compared, for strings up to a certain length, and how far they look ahead.
const LENGTHS: usize = 3;
const COMPARED: usize = 48;
const AHEAD: usize = 64;

/// How many cells further a shorter string has to reach while a decoder still learns, because it learns less from it.
const LESSON: usize = 2;

/// Compresses the cells of a `Drawing` to the data of a GIF. All indices, also the `transparent` one, have at most
/// `bits` bits, and there are at least two of them. The parts are compressed on different cores. Each begins with
/// nothing learned, so it should not be small.
pub(super) fn compress(cells: &[u16], transparent: u8, bits: u32, parts: usize) -> Vec<u8> {
    let mut codes: Vec<Vec<u16>> = vec![Vec::new(); parts.max(1)];
    let size = cells.len().div_ceil(codes.len()).max(1);
    let workers = parallel::workers(codes.len(), 1);
    parallel::for_each(workers, cells.chunks(size).zip(&mut codes), || {
        move |(cells, codes): (&[u16], &mut Vec<u16>)| encode(cells, transparent, bits, codes)
    });
    let end = (1 << bits) + 1;
    pack(codes.iter().flatten().copied().chain([end]), bits)
}

fn encode(cells: &[u16], transparent: u8, bits: u32, codes: &mut Vec<u16>) {
    let clear = 1 << bits;
    codes.push(clear);
    let mut known = Dictionary::new(clear, transparent);
    let mut done = known.learn(cells, codes);
    if done == cells.len() {
        return;
    }
    let mut rival = Dictionary::new(clear, transparent);
    let (mut old, mut new) = (Vec::new(), Vec::new());
    while done < cells.len() {
        // The next pixels are written twice: once with what is known, and once with a dictionary that starts again.
        let rest = &cells[done..];
        new.clear();
        rival.forget();
        let learned = rival.learn(rest, &mut new);
        let affordable = (cost(new.len(), bits) - 1) / MOST_BITS as usize;
        old.clear();
        if let Some(count) = known.recall(rest, learned, affordable, &mut old) {
            codes.append(&mut old);
            done += count;
        } else {
            codes.push(clear);
            codes.append(&mut new);
            done += learned;
            mem::swap(&mut known, &mut rival);
        }
    }
}

/// The strings a decoder knows at a certain point. Each is a shorter one and another symbol.
struct Dictionary {
    /// An open hash table. A number consists of the code of the shorter string, the symbol, and the code of the longer
    /// string. Zero is a free place.
    slots: Vec<u32>,
    /// The first symbol of every string.
    first: Vec<u8>,
    clear: u16,
    transparent: u8,
    /// The code for the next string that is learned.
    next: u16,
    /// The code that has been written last.
    last: Option<u16>,
}

impl Dictionary {
    fn new(clear: u16, transparent: u8) -> Self {
        let first = (0..CODES).map(|code| if code < clear { code as u8 } else { 0 }).collect();
        Self { slots: vec![0; SLOTS], first, clear, transparent, next: clear + 2, last: None }
    }

    fn forget(&mut self) {
        self.slots.fill(0);
        self.next = self.clear + 2;
        self.last = None;
    }

    /// Writes cells until there is no code left for another string. Returns how many.
    fn learn(&mut self, cells: &[u16], codes: &mut Vec<u16>) -> usize {
        let mut done = 0;
        while done < cells.len() && self.next < CODES {
            let (code, length) = self.step(&cells[done..]);
            codes.push(code);
            done += length;
        }
        done
    }

    /// Writes at least `enough` cells, unless that takes more than `most` codes. Returns how many.
    fn recall(&mut self, cells: &[u16], enough: usize, most: usize, codes: &mut Vec<u16>) -> Option<usize> {
        let mut done = 0;
        while done < enough {
            if codes.len() == most {
                return None;
            }
            let (code, length) = self.step(&cells[done..]);
            codes.push(code);
            done += length;
        }
        Some(done)
    }

    /// Chooses the next string. Returns its code, and how many cells it stands for.
    fn step(&mut self, cells: &[u16]) -> (u16, usize) {
        let Some(last) = self.last.filter(|_| self.next < CODES) else {
            let (code, length) = self.choose(cells);
            self.last = Some(code);
            return (code, length);
        };
        // With the next code a decoder learns the last string and the first symbol of this one. If this one is to be
        // the very string that is learned, both begin with the same symbol.
        let guess = self.first[usize::from(last)];
        self.first[usize::from(self.next)] = guess;
        let slot = self.insert(last, guess);
        let (code, length) = self.choose(cells);
        let symbol = self.first[usize::from(code)];
        if symbol != guess {
            if let Some(slot) = slot {
                self.slots[slot] = 0;
            }
            self.insert(last, symbol);
        }
        self.next += 1;
        self.last = Some(code);
        (code, length)
    }

    /// The longest string, or a slightly shorter one if the one after it reaches further then.
    fn choose(&self, cells: &[u16]) -> (u16, usize) {
        let (longest, codes) = self.longest(cells);
        let mut best = (codes[0], longest);
        if longest > COMPARED {
            return best;
        }
        let reach = |length: usize| match &cells[length..cells.len().min(length + AHEAD)] {
            [] => length,
            next => length + self.longest(next).0,
        };
        let mut farthest = reach(longest) + if self.next < CODES { LESSON } else { 0 };
        for (shorter, code) in codes.into_iter().enumerate().take(longest).skip(1) {
            let reached = reach(longest - shorter);
            if reached > farthest {
                farthest = reached;
                best = (code, longest - shorter);
            }
        }
        best
    }

    /// The length of the longest string that the next cells can be written with, and the codes for this length and for
    /// those that are one and two cells shorter.
    fn longest(&self, cells: &[u16]) -> (usize, [u16; LENGTHS]) {
        let (mut ways, mut count) = ([0; WAYS], 0);
        for symbol in self.symbols(cells[0]) {
            ways[count] = u16::from(symbol);
            count += 1;
        }
        let mut codes = [ways[0]; LENGTHS];
        let mut length = 1;
        while let Some(&cell) = cells.get(length) {
            let (mut longer, mut found) = ([0; WAYS], 0);
            for &way in &ways[..count] {
                for symbol in self.symbols(cell) {
                    if found < WAYS
                        && let Some(code) = self.find(way, symbol)
                    {
                        longer[found] = code;
                        found += 1;
                    }
                }
            }
            if found == 0 {
                break;
            }
            (ways, count) = (longer, found);
            codes = [ways[0], codes[0], codes[1]];
            length += 1;
        }
        (length, codes)
    }

    /// What can be written for a cell, the better choice first.
    fn symbols(&self, cell: u16) -> impl Iterator<Item = u8> {
        let index = cell as u8;
        let (first, second) = match cell {
            ..STAYS => (index, None),
            STAYS..LEAVE_OUT => (index, Some(self.transparent)),
            LEAVE_OUT.. => (self.transparent, Some(index)),
        };
        iter::once(first).chain(second)
    }

    /// The code of a string and another symbol, if that is known.
    fn find(&self, string: u16, symbol: u8) -> Option<u16> {
        match self.slots[self.slot(string, symbol)] {
            0 => None,
            entry => Some(entry as u16 % CODES),
        }
    }

    /// Learns a string and another symbol with the next code. Returns its slot, unless it is known already.
    fn insert(&mut self, string: u16, symbol: u8) -> Option<usize> {
        let slot = self.slot(string, symbol);
        if self.slots[slot] != 0 {
            return None;
        }
        self.slots[slot] = (key(string, symbol) << MOST_BITS) | u32::from(self.next);
        Some(slot)
    }

    /// Where a string and another symbol are, or where they would have to be.
    fn slot(&self, string: u16, symbol: u8) -> usize {
        let key = key(string, symbol);
        let mut slot = (key.wrapping_mul(0x9E37_79B1) >> (u32::BITS - SLOT_BITS)) as usize;
        while self.slots[slot] != 0 && self.slots[slot] >> MOST_BITS != key {
            slot = (slot + 1) % SLOTS;
        }
        slot
    }
}

fn key(string: u16, symbol: u8) -> u32 {
    (u32::from(string) << 8) | u32::from(symbol)
}

/// How many bits a code has. That grows with the strings a decoder knows.
struct Width {
    bits: u32,
    next: u32,
    is_first: bool,
}

impl Width {
    /// After a clear code. `bits` are those of a symbol.
    fn new(bits: u32) -> Self {
        Self { bits: bits + 1, next: (1 << bits) + 2, is_first: true }
    }

    /// Goes on to the next code.
    fn advance(&mut self) {
        // There is nothing to be learned from the first one.
        if mem::take(&mut self.is_first) || self.next == u32::from(CODES) {
            return;
        }
        self.next += 1;
        if self.next == 1 << self.bits && self.bits < MOST_BITS {
            self.bits += 1;
        }
    }
}

/// The bits that a clear code and some codes after it take. The clear code comes when a dictionary is full.
fn cost(codes: usize, bits: u32) -> usize {
    let mut width = Width::new(bits);
    let mut cost = MOST_BITS as usize;
    for _ in 0..codes {
        cost += width.bits as usize;
        width.advance();
    }
    cost
}

/// Joins codes to bytes, the low bits first.
fn pack(codes: impl Iterator<Item = u16>, bits: u32) -> Vec<u8> {
    let mut bytes = Vec::new();
    let mut width = Width::new(bits);
    let (mut waiting, mut filled) = (0_u32, 0);
    for code in codes {
        waiting |= u32::from(code) << filled;
        filled += width.bits;
        while filled >= 8 {
            bytes.push(waiting as u8);
            waiting >>= 8;
            filled -= 8;
        }
        if code == 1 << bits {
            width = Width::new(bits);
        } else {
            width.advance();
        }
    }
    if filled > 0 {
        bytes.push(waiting as u8);
    }
    bytes
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use super::*;

    /// What a decoder reads from compressed cells: an index for each.
    fn decompress(data: &[u8], bits: u32, count: usize) -> Vec<u8> {
        let mut file = b"GIF89a".to_vec();
        let (width, height) = (count as u16, 1_u16);
        file.extend([width.to_le_bytes(), height.to_le_bytes()].concat());
        file.extend([0x80 | (bits - 1) as u8, 0, 0]);
        file.extend(vec![0; 3 << bits]);
        file.extend([0x2C, 0, 0, 0, 0]);
        file.extend([width.to_le_bytes(), height.to_le_bytes()].concat());
        file.extend([0, bits as u8]);
        for block in data.chunks(255) {
            file.push(block.len() as u8);
            file.extend(block);
        }
        file.extend([0, 0x3B]);
        let mut options = ::gif::DecodeOptions::new();
        options.check_lzw_end_code(true);
        let mut decoder = options.read_info(&file[..]).unwrap();
        decoder.read_next_frame().unwrap().unwrap().buffer.to_vec()
    }

    /// Compresses cells, and checks that every pixel comes out as it should. Returns the size.
    fn check(cells: &[u16], transparent: u8, bits: u32, parts: usize) -> usize {
        let data = compress(cells, transparent, bits, parts);
        let indices = decompress(&data, bits, cells.len());
        assert_eq!(indices.len(), cells.len());
        for (cell, index) in cells.iter().zip(indices) {
            assert!(index == *cell as u8 || (*cell >= STAYS && index == transparent), "{cell:#x} became {index}");
        }
        data.len()
    }

    /// The size with the encoder that everybody uses.
    fn usual_size(cells: &[u16], transparent: u8) -> usize {
        let indices = |cell: &u16| if *cell >= LEAVE_OUT { transparent } else { *cell as u8 };
        let mut frame = ::gif::Frame {
            width: cells.len() as u16,
            height: 1,
            buffer: Cow::Owned(cells.iter().map(indices).collect()),
            ..Default::default()
        };
        frame.make_lzw_pre_encoded();
        frame.buffer.len() - 1
    }

    /// Numbers without a pattern, the same ones every time.
    fn dice(seed: u32) -> impl FnMut(u32) -> u32 {
        let mut state = seed;
        move |sides| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 12) % sides
        }
    }

    /// Rows of 300 pixels with letters, each in one of a few shapes.
    fn text(rows: usize) -> Vec<u16> {
        let mut roll = dice(3);
        let mut cells = vec![0; rows * 300];
        for top in (0..rows - 10).step_by(14) {
            for left in (4..290).step_by(8) {
                let shape = roll(26);
                for (index, bit) in (0..60).zip((0..5).cycle()) {
                    let is_ink = ((shape * 7 + 3) >> bit) & 1 == 1 && index % 12 < 9;
                    if is_ink {
                        let cell = (top + index / 6) * 300 + left + index % 6;
                        cells[cell] = 1 + (shape as u16 + index as u16) % 5;
                    }
                }
            }
        }
        cells
    }

    #[test]
    fn decoders_read_everything() {
        let mut roll = dice(1);
        for bits in 2..=8 {
            let most = 1 << bits;
            let noise: Vec<u16> = (0..60_000).map(|_| roll(most) as u16).collect();
            check(&noise, (most - 1) as u8, bits, 1);
            check(&noise, (most - 1) as u8, bits, 5);
            check(&vec![1; 60_000], 0, bits, 1);
        }
        for length in 1..40 {
            check(&vec![2; length], 3, 2, 1);
            check(&(0..length).map(|index| (index % 3) as u16).collect::<Vec<_>>(), 3, 2, 4);
        }
        check(&text(200), 9, 4, 1);
    }

    #[test]
    fn pixels_that_stay_are_written_either_way() {
        let mut roll = dice(2);
        let flags = [0, STAYS, STAYS | LEAVE_OUT];
        for bits in [2, 5, 8] {
            let transparent = ((1 << bits) - 1) as u8;
            let cells: Vec<u16> = (0..50_000_usize)
                .map(|index| {
                    let flag = if (index / 50).is_multiple_of(2) { 0 } else { flags[roll(3) as usize] };
                    (roll(u32::from(transparent)) as u16 / 2) | flag
                })
                .collect();
            check(&cells, transparent, bits, 1);
        }
    }

    #[test]
    fn smaller_than_the_usual_encoder() {
        let text = text(200);
        let (ours, theirs) = (check(&text, 9, 4, 1), usual_size(&text, 9));
        println!("text: {ours} instead of {theirs} bytes");
        assert!(ours * 100 < theirs * 97, "{ours} instead of {theirs} bytes");

        // A page that has moved: the background and some of the ink stay.
        let moved: Vec<u16> = text[300 * 14..]
            .iter()
            .zip(&text)
            .map(|(new, old)| if new == old { new | STAYS | LEAVE_OUT } else { *new })
            .collect();
        let (ours, theirs) = (check(&moved, 9, 4, 1), usual_size(&moved, 9));
        println!("a page that moves: {ours} instead of {theirs} bytes");
        assert!(ours * 100 < theirs * 82, "{ours} instead of {theirs} bytes");
    }

    #[test]
    fn a_long_run_takes_few_codes() {
        // n codes are enough for n (n + 1) / 2 pixels of the same color.
        let codes = |count: usize| {
            let mut codes = Vec::new();
            encode(&vec![5; count], 7, 3, &mut codes);
            codes.len() - 1
        };
        assert_eq!(codes(1), 1);
        assert_eq!(codes(6), 3);
        assert_eq!(codes(5050), 100);
    }

    #[test]
    fn codes_get_longer_at_the_right_moment() {
        // The first code after a clear code teaches nothing. The second one is for string 6, the third one for 7.
        let mut width = Width::new(2);
        let bits: Vec<u32> = (0..5)
            .map(|_| {
                let bits = width.bits;
                width.advance();
                bits
            })
            .collect();
        assert_eq!(bits, [3, 3, 3, 4, 4]);
        assert_eq!(cost(5, 2), 12 + 3 + 3 + 3 + 4 + 4);
        assert_eq!(pack([4, 1, 6, 5].into_iter(), 2), [0b1000_1100, 0b1011]);
    }
}
