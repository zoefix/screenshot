//! Large blocks come straight from the system and go straight back.
//!
//! The app stays open for weeks, while each capture needs tens of megabytes for a moment. The system's allocator keeps
//! freed blocks for the next request, so all of that would count as memory of the app until the next restart. Linux and
//! Windows return blocks of this size on their own.

use std::alloc::{GlobalAlloc, Layout, System};
use std::ptr;

#[global_allocator]
static MEMORY: Frugal = Frugal;

/// From this size on a block is mapped.
const LARGE: usize = 128 * 1024;

/// Mapped blocks end at multiples of this: the page size of Apple silicon, and a multiple of the one of Intel Macs.
const GRAIN: usize = 16 * 1024;

/// The label of the blocks in `vmmap` and Instruments, the first one that is free for apps to use.
const TAG: libc::c_int = 240 << 24;

struct Frugal;

fn is_mapped(layout: &Layout) -> bool {
    layout.size() >= LARGE && layout.align() <= 4096
}

fn mapped_size(size: usize) -> usize {
    size.next_multiple_of(GRAIN)
}

/// Maps a block of zeros, at `place` if that is free. Returns null when the system has no more memory.
fn map(place: *mut u8, size: usize) -> *mut u8 {
    let access = libc::PROT_READ | libc::PROT_WRITE;
    // SAFETY: Without MAP_FIXED this never replaces an existing mapping.
    let block = unsafe { libc::mmap(place.cast(), size, access, libc::MAP_ANON | libc::MAP_PRIVATE, TAG, 0) };
    if block == libc::MAP_FAILED { ptr::null_mut() } else { block.cast() }
}

/// # Safety
/// The range has to be one that `map` returned, or whole grains at the end of one.
unsafe fn unmap(block: *mut u8, size: usize) {
    // SAFETY: Nobody uses the range any more, as the caller promises.
    let result = unsafe { libc::munmap(block.cast(), size) };
    debug_assert_eq!(result, 0);
}

// SAFETY: Whether a block is mapped follows from its layout alone, so it is freed the way it was made.
unsafe impl GlobalAlloc for Frugal {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        if is_mapped(&layout) {
            return map(ptr::null_mut(), mapped_size(layout.size()));
        }
        // SAFETY: The caller's promises are the same.
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if is_mapped(&layout) {
            return map(ptr::null_mut(), mapped_size(layout.size()));
        }
        // SAFETY: The caller's promises are the same.
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, block: *mut u8, layout: Layout) {
        if is_mapped(&layout) {
            // SAFETY: `alloc` mapped the block with this size.
            return unsafe { unmap(block, mapped_size(layout.size())) };
        }
        // SAFETY: `alloc` got the block from there.
        unsafe { System.dealloc(block, layout) }
    }

    unsafe fn realloc(&self, block: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // SAFETY: The caller promises that the new size is valid for this alignment.
        let new_layout = unsafe { Layout::from_size_align_unchecked(new_size, layout.align()) };
        match (is_mapped(&layout), is_mapped(&new_layout)) {
            // SAFETY: The caller's promises are the same.
            (false, false) => return unsafe { System.realloc(block, layout, new_size) },
            (true, true) => {
                let (size, new_size) = (mapped_size(layout.size()), mapped_size(new_size));
                // SAFETY: Both sizes lie within the block or at its end.
                let end = unsafe { block.add(size.min(new_size)) };
                if new_size <= size {
                    if new_size < size {
                        // SAFETY: These are whole grains at the end of the block.
                        unsafe { unmap(end, size - new_size) };
                    }
                    return block;
                }
                let more = map(end, new_size - size);
                if more == end {
                    return block;
                }
                if !more.is_null() {
                    // SAFETY: It was mapped just now.
                    unsafe { unmap(more, new_size - size) };
                }
            }
            _ => {}
        }
        // SAFETY: Both blocks are at least as large as the smaller size, and the old one is given up only once the new
        // one has its content.
        unsafe {
            let new_block = self.alloc(new_layout);
            if !new_block.is_null() {
                ptr::copy_nonoverlapping(block, new_block, layout.size().min(new_size));
                self.dealloc(block, layout);
            }
            new_block
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn blocks_keep_their_content_at_any_size() {
        let mut bytes: Vec<u8> = Vec::new();
        for step in 0..40_usize {
            bytes.extend((0..50_000).map(|index| (index * 7 + step) as u8));
        }
        let expected = |index: usize| ((index % 50_000) * 7 + index / 50_000) as u8;
        assert!(bytes.iter().enumerate().all(|(index, &byte)| byte == expected(index)));
        for length in [1_999_999, 1_000_001, 262_144, 131_073, 131_072, 131_071, 5_000, 1] {
            bytes.truncate(length);
            bytes.shrink_to_fit();
            assert!(bytes.iter().enumerate().all(|(index, &byte)| byte == expected(index)), "{length}");
        }
    }

    #[test]
    fn zeroed_blocks_are_zero_even_where_others_were() {
        for _ in 0..20 {
            let mut bytes = vec![0_u8; 300_000];
            assert!(bytes.iter().all(|&byte| byte == 0));
            bytes.fill(0xAA);
        }
    }

    #[test]
    fn large_alignments_work_as_well() {
        #[repr(align(65536))]
        #[derive(Clone)]
        struct Aligned([u8; 65536]);
        let blocks = vec![Aligned([3; 65536]); 5];
        assert!(blocks.iter().all(|block| std::ptr::from_ref(block).addr().is_multiple_of(65536) && block.0[9] == 3));
    }
}
