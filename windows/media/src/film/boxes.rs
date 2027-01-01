//! The building blocks of an MP4 file: boxes with a size, a name, and more boxes or numbers inside. All numbers begin
//! with their highest byte.

#[derive(Debug, Default)]
pub struct Boxes(Vec<u8>);

impl Boxes {
    pub fn with_room(bytes: usize) -> Self {
        Self(Vec::with_capacity(bytes))
    }

    pub fn add(&mut self, name: &[u8; 4], fill: impl FnOnce(&mut Self)) {
        let start = self.0.len();
        self.u32s(&[0]);
        self.bytes(name);
        fill(self);
        let size = (self.0.len() - start) as u32;
        self.0[start..start + 4].copy_from_slice(&size.to_be_bytes());
    }

    /// A box that begins with its version and some flags.
    pub fn add_full(&mut self, name: &[u8; 4], version: u8, flags: u32, fill: impl FnOnce(&mut Self)) {
        self.add(name, |inner| {
            inner.u32s(&[u32::from(version) << 24 | flags]);
            fill(inner);
        });
    }

    /// How many entries there are, and then all of them.
    pub fn list<T>(&mut self, entries: impl Iterator<Item = T>, mut write: impl FnMut(&mut Self, T)) {
        let start = self.0.len();
        self.u32s(&[0]);
        let mut count = 0_u32;
        for entry in entries {
            write(self, entry);
            count += 1;
        }
        self.0[start..start + 4].copy_from_slice(&count.to_be_bytes());
    }

    pub fn bytes(&mut self, bytes: &[u8]) {
        self.0.extend_from_slice(bytes);
    }

    pub fn zeros(&mut self, count: usize) {
        self.0.resize(self.0.len() + count, 0);
    }

    pub fn u16s(&mut self, numbers: &[u16]) {
        self.0.extend(numbers.iter().flat_map(|number| number.to_be_bytes()));
    }

    pub fn u32s(&mut self, numbers: &[u32]) {
        self.0.extend(numbers.iter().flat_map(|number| number.to_be_bytes()));
    }

    pub fn u64s(&mut self, numbers: &[u64]) {
        self.0.extend(numbers.iter().flat_map(|number| number.to_be_bytes()));
    }

    /// Times take twice the room in boxes of version 1.
    pub fn time(&mut self, version: u8, time: u64) {
        if version == 0 { self.u32s(&[time as u32]) } else { self.u64s(&[time]) }
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.0
    }
}

/// The version of a box that has room for this time.
pub fn version_for(time: u64) -> u8 {
    u8::from(time > u64::from(u32::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boxes_know_their_size() {
        let mut boxes = Boxes::default();
        boxes.add(b"outs", |outer| {
            outer.add_full(b"insi", 1, 7, |inner| inner.u16s(&[0x0102]));
            outer.bytes(b"x");
        });
        let expected = b"\0\0\0\x17outs\0\0\0\x0einsi\x01\0\0\x07\x01\x02x";
        assert_eq!(boxes.into_bytes(), expected);
    }

    #[test]
    fn lists_know_their_length() {
        let mut boxes = Boxes::default();
        boxes.list([5_u16, 6].into_iter(), |inner, number| inner.u16s(&[number]));
        boxes.list(std::iter::empty::<u16>(), |inner, number| inner.u16s(&[number]));
        assert_eq!(boxes.into_bytes(), [0, 0, 0, 2, 0, 5, 0, 6, 0, 0, 0, 0]);
    }

    #[test]
    fn long_times_take_more_room() {
        assert_eq!((version_for(u32::MAX.into()), version_for(1 << 32)), (0, 1));
        let mut boxes = Boxes::with_room(12);
        boxes.time(0, 258);
        boxes.time(1, 1 << 32);
        assert_eq!(boxes.into_bytes(), [0, 0, 1, 2, 0, 0, 0, 1, 0, 0, 0, 0]);
    }
}
