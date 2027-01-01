//! An aid knows everything in a window by a number, which has to stay the same for as long as the thing is there.

/// How many bits are left for the things of one kind.
const ROOM: u32 = 24;
const MOST: u32 = (1 << ROOM) - 1;

/// Each window has kinds of its own. The last one would be the number for nothing at all.
pub const fn number(kind: u8, index: usize) -> u32 {
    ((kind as u32) << ROOM) | (index as u32 & MOST)
}

pub const fn kind_of(number: u32) -> (u8, usize) {
    ((number >> ROOM) as u8, (number & MOST) as usize)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn things_of_different_kinds_have_different_numbers() {
        assert_eq!(kind_of(number(3, 70_000)), (3, 70_000));
        assert_eq!(kind_of(number(0, 0)), (0, 0));
        assert_ne!(number(1, 2), number(2, 1));
        // One that is too large stays within its kind.
        assert_eq!(kind_of(number(9, usize::MAX)), (9, 0xFF_FFFF));
        assert_ne!(number(254, usize::MAX), u32::MAX);
    }
}
