//! Recordings of a screen that has never existed, the same ones every time and at any size. The tests and the benchmark
//! share them.

/// Pictures that follow each other.
pub struct Recording {
    pub name: &'static str,
    pub width: usize,
    pub height: usize,
    pub pictures: usize,
    /// How long each picture stays.
    pub milliseconds: u32,
    draw: fn(&mut Canvas, usize),
}

impl Recording {
    /// What people record most of the time.
    pub fn all(width: usize, height: usize, pictures: usize) -> [Self; 5] {
        let recording = |name, draw| Self { name, width, height, pictures, milliseconds: 67, draw };
        [
            recording("typing", typing),
            recording("a window that moves", moving_window),
            recording("scrolling", scrolling),
            recording("a video in a corner", video),
            recording("a fade", fade),
        ]
    }

    /// The pixels of a picture: blue, green, red and alpha.
    pub fn picture(&self, index: usize) -> Vec<u8> {
        let mut canvas =
            Canvas { width: self.width, height: self.height, pixels: vec![[0; 4]; self.width * self.height] };
        (self.draw)(&mut canvas, index);
        canvas.pixels.into_flattened()
    }
}

/// Red, green and blue.
type Color = [u8; 3];

const WHITE: Color = [255, 255, 255];
const INK: Color = [32, 32, 36];
const GREY: Color = [140, 140, 146];
const SIDEBAR: Color = [240, 240, 243];
const LINE: Color = [214, 214, 218];
const BLUE: Color = [0, 122, 255];

struct Canvas {
    width: usize,
    height: usize,
    pixels: Vec<[u8; 4]>,
}

impl Canvas {
    fn fill(&mut self, [x, y, width, height]: [usize; 4], [red, green, blue]: Color) {
        let columns = x.min(self.width)..(x + width).min(self.width);
        for row in self.pixels.chunks_exact_mut(self.width).skip(y).take(height) {
            row[columns.clone()].fill([blue, green, red, 255]);
        }
    }

    /// Letters 6 wide and 9 high, 8 from one to the next, with soft edges. There are 32 different ones.
    fn text(&mut self, seed: usize, x: usize, y: usize, letters: usize, ink: Color, paper: Color) {
        for letter in 0..letters {
            let shape = mix(seed * 1000 + letter) % 32;
            if shape == 0 {
                continue;
            }
            for (column, row) in (0..9).flat_map(|row| (0..6).map(move |column| (column, row))) {
                let bar = |bit: usize| (shape >> bit) & 1 == 1;
                let coverage = match (column, row) {
                    (0, _) if bar(0) || row > 3 => 255,
                    (1, _) if bar(0) || row > 3 => 96,
                    (1..5, 0) if bar(1) => 255,
                    (1..5, 4) => 255,
                    (1..5, 5) => 64,
                    (1..5, 8) if bar(2) => 255,
                    (4, 5..8) if bar(3) => 160,
                    (5, 1..8) if bar(4) => 255,
                    _ => 0,
                };
                let color = std::array::from_fn(|channel| between(paper[channel], ink[channel], coverage, 255));
                if coverage > 0 {
                    self.fill([x + letter * 8 + column, y + row, 1, 1], color);
                }
            }
        }
    }

    /// Lines of text from `top` to `bottom`, of which the first is the one with the number `first`.
    fn page(&mut self, [x, top, width, height]: [usize; 4], first: usize, paper: Color) {
        for line in 0..height / 14 {
            let number = first + line;
            let letters = if number % 6 == 5 { 0 } else { (width / 8) * (60 + mix(number) % 40) / 100 };
            self.text(number, x, top + line * 14, letters, INK, paper);
        }
    }

    /// A window with a title, a list on the left and room for something on the right.
    fn window(&mut self, [x, y, width, height]: [usize; 4]) {
        self.fill([x, y, width, height], WHITE);
        self.fill([x, y, width, 18], SIDEBAR);
        self.fill([x, y + 18, width, 1], LINE);
        for (index, color) in [[255, 95, 87], [254, 188, 46], [40, 200, 64]].into_iter().enumerate() {
            self.fill([x + 6 + index * 12, y + 6, 7, 7], color);
        }
        let list = width / 4;
        self.fill([x, y + 19, list, height - 19], SIDEBAR);
        self.fill([x + list, y + 19, 1, height - 19], LINE);
        for line in 0..(height - 19) / 16 {
            let is_chosen = line == 1;
            let paper = if is_chosen { BLUE } else { SIDEBAR };
            self.fill([x + 4, y + 21 + line * 16, list - 8, 13], paper);
            let ink = if is_chosen { WHITE } else { GREY };
            self.text(500 + line, x + 6, y + 23 + line * 16, (list - 12) / 8, ink, paper);
        }
    }

    /// A gradient that changes in both directions.
    fn desktop(&mut self) {
        let (width, height) = (self.width, self.height);
        for (index, pixel) in self.pixels.iter_mut().enumerate() {
            let (x, y) = (index % width, index / width);
            *pixel = [between(140, 200, y, height), between(80, 120, x, width), between(30, 90, y, height), 255];
        }
    }
}

/// A line grows letter by letter, with a cursor at its end.
fn typing(canvas: &mut Canvas, index: usize) {
    let (width, height) = (canvas.width, canvas.height);
    canvas.window([0, 0, width, height]);
    let left = width / 4 + 8;
    canvas.page([left, 26, width - left - 8, height - 60], 0, WHITE);
    let y = height - 30;
    canvas.text(77, left, y, index, INK, WHITE);
    canvas.fill([left + index * 8, y - 2, 1, 13], BLUE);
}

fn moving_window(canvas: &mut Canvas, index: usize) {
    let (width, height) = (canvas.width, canvas.height);
    canvas.desktop();
    let (x, y) = (width / 12 + index * width / 60, height / 10 + index * height / 80);
    canvas.window([x, y, width / 2, height / 2]);
    let left = width / 8 + 8;
    canvas.page([x + left, y + 26, width / 2 - left - 4, height / 2 - 30], 40, WHITE);
}

fn scrolling(canvas: &mut Canvas, index: usize) {
    let (width, height) = (canvas.width, canvas.height);
    canvas.window([0, 0, width, height]);
    let (left, offset) = (width / 4 + 8, index * 7);
    // The page begins above the window, which covers what is out of sight.
    let mut page = Canvas { width, height: height + 14, pixels: vec![[255; 4]; width * (height + 14)] };
    page.page([left, 0, width - left - 8, height + 14], offset / 14, WHITE);
    let source = page.pixels.chunks_exact(width).skip(offset % 14);
    for (row, source) in canvas.pixels.chunks_exact_mut(width).skip(24).zip(source) {
        row[left..].copy_from_slice(&source[left..]);
    }
}

/// Soft shapes with grain, as a camera would record them.
fn video(canvas: &mut Canvas, index: usize) {
    let (width, height) = (canvas.width, canvas.height);
    canvas.window([0, 0, width, height]);
    let left = width / 4 + 8;
    canvas.page([left, 26, width - left - 8, height - 30], 9, WHITE);
    let (columns, rows) = (width / 3, height / 3);
    for (y, row) in canvas.pixels.chunks_exact_mut(width).skip(height - rows - 8).take(rows).enumerate() {
        for (x, pixel) in row[width - columns - 8..width - 8].iter_mut().enumerate() {
            let grain = mix((index * 512 + y) * 2048 + x) % 9;
            let wave = |position: usize, length: usize| {
                let place = position % length;
                between(40, 200, place.min(length - place), length / 2) as usize
            };
            let red = wave(x + index * 5, columns + 40);
            let green = wave(y * 2 + x + index * 3, columns * 2);
            let blue = wave(y + 4000 - index * 4, rows + 30);
            *pixel = [(blue + grain) as u8, (green + grain) as u8, (red + grain) as u8, 255];
        }
    }
}

/// One window turns into another one, and stays then.
fn fade(canvas: &mut Canvas, index: usize) {
    let (width, height) = (canvas.width, canvas.height);
    canvas.window([0, 0, width, height]);
    let mut other = Canvas { width, height, pixels: vec![[230, 210, 200, 255]; width * height] };
    other.page([12, 12, width - 24, height - 20], 70, [200, 210, 230]);
    let amount = index.min(8);
    for (pixel, other) in canvas.pixels.iter_mut().zip(&other.pixels) {
        *pixel = std::array::from_fn(|channel| between(pixel[channel], other[channel], amount, 8));
    }
}

/// A part of the way from one level to another.
fn between(from: u8, to: u8, part: usize, whole: usize) -> u8 {
    let (from, to) = (usize::from(from), usize::from(to));
    ((from * (whole - part) + to * part + whole / 2) / whole) as u8
}

/// A number without a pattern for every number.
pub fn mix(number: usize) -> usize {
    let mixed = (number as u32 ^ 0x5BD1_E995).wrapping_mul(0x9E37_79B1);
    let mixed = (mixed ^ (mixed >> 15)).wrapping_mul(0x85EB_CA77);
    (mixed ^ (mixed >> 13)) as usize
}
