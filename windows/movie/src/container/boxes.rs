//! The boxes that such a file consists of: a length, four letters that say what it is, and whatever is in it, which may
//! be more boxes.

/// What a box is.
pub type Kind = [u8; 4];

/// No box has more of them in it.
const MOST: usize = 1_000;

/// Takes bytes from the front. They may come from anywhere, so there is nothing where too few of them are left.
#[derive(Debug, Clone, Copy)]
pub struct Bytes<'a>(pub &'a [u8]);

impl<'a> Bytes<'a> {
    pub fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(count)?;
        self.0 = rest;
        Some(taken)
    }

    pub fn array<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.take(N)?.try_into().ok()
    }

    pub fn u16(&mut self) -> Option<u16> {
        self.array().map(u16::from_be_bytes)
    }

    pub fn u32(&mut self) -> Option<u32> {
        self.array().map(u32::from_be_bytes)
    }

    pub fn u64(&mut self) -> Option<u64> {
        self.array().map(u64::from_be_bytes)
    }

    /// Many boxes begin with their version, which says how long their numbers are. The flags behind it do not matter.
    pub fn version(&mut self) -> Option<u8> {
        self.array::<4>().map(|[version, ..]| version)
    }

    /// A number that got longer with version 1.
    pub fn long(&mut self, version: u8) -> Option<u64> {
        if version == 0 { self.u32().map(u64::from) } else { self.u64() }
    }

    /// The next box, without its length and its kind.
    fn next(&mut self) -> Option<(Kind, Self)> {
        let all = self.0.len() as u64;
        let length = self.u32()?;
        let kind = self.array()?;
        let length = match length {
            // Until the end.
            0 => all - 8,
            1 => self.u64()?.checked_sub(16)?,
            length => u64::from(length).checked_sub(8)?,
        };
        Some((kind, Self(self.take(usize::try_from(length).ok()?)?)))
    }

    /// All boxes that are left.
    pub fn boxes(mut self) -> Option<Inside<'a>> {
        let mut boxes = Vec::new();
        // Some programs leave a few zeros behind the last one.
        while self.0.len() >= 8 {
            boxes.push(self.next()?);
            if boxes.len() > MOST {
                return None;
            }
        }
        Some(Inside(boxes))
    }
}

/// What is in a box.
#[derive(Debug)]
pub struct Inside<'a>(pub Vec<(Kind, Bytes<'a>)>);

impl<'a> Inside<'a> {
    /// The first box of a kind.
    pub fn get(&self, kind: &Kind) -> Option<Bytes<'a>> {
        self.0.iter().find(|(one, _)| one == kind).map(|(_, contents)| *contents)
    }
}

/// Puts boxes together.
#[derive(Debug, Default)]
pub struct Boxes(pub Vec<u8>);

impl Boxes {
    pub fn add(&mut self, kind: &Kind, fill: impl FnOnce(&mut Self)) {
        let start = self.0.len();
        self.u32(0);
        self.bytes(kind);
        fill(self);
        // Only what describes a movie goes through here, and that never gets longer than such a number can say.
        let length = (self.0.len() - start) as u32;
        self.0[start..start + 4].copy_from_slice(&length.to_be_bytes());
    }

    /// One that begins with a version and flags.
    pub fn add_full(&mut self, kind: &Kind, version: u8, flags: u32, fill: impl FnOnce(&mut Self)) {
        self.add(kind, |inside| {
            inside.u32(u32::from(version) << 24 | flags);
            fill(inside);
        });
    }

    pub fn bytes(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }

    pub fn zeros(&mut self, count: usize) {
        self.0.resize(self.0.len() + count, 0);
    }

    pub fn u16(&mut self, number: u16) {
        self.bytes(&number.to_be_bytes());
    }

    pub fn u32(&mut self, number: u32) {
        self.bytes(&number.to_be_bytes());
    }

    pub fn u64(&mut self, number: u64) {
        self.bytes(&number.to_be_bytes());
    }

    /// A number that got longer with version 1.
    pub fn long(&mut self, version: u8, number: u64) {
        if version == 0 { self.u32(number as u32) } else { self.u64(number) }
    }
}
