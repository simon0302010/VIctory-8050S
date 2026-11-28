//! Growing a heap block without Wine's byte-by-byte copy.
//!
//! Rust's `System` allocator grows a block with `HeapReAlloc`. Under Wine,
//! when the block cannot grow where it is, `RtlReAllocateHeap` moves it with
//! ntdll's own `memcpy` (dlls/ntdll/heap.c), which is a loop of one byte a
//! step (dlls/ntdll/string.c). A profile of a drive through the city
//! (2026-11-28, 20 s, all CPUs) had 3,549 samples in that loop, 1,605 of them
//! on the submitting thread (5% of it), the thread every frame waits for.
//!
//! [`realloc`] asks the heap to grow the block in place only; when it cannot,
//! it makes a new block, copies with the C runtime's `memcpy` (SSE2 under
//! Wine) and frees the old one. Blocks aligned past what the heap gives
//! (`System` keeps a header in front of those) go to `System` unchanged.

use std::alloc::{GlobalAlloc, Layout, System};

/// What `HeapAlloc` aligns every block to on x86-64 (std's `MIN_ALIGN`):
/// `System` hands out such blocks straight from the heap.
const HEAP_ALIGN: usize = 16;

/// [`GlobalAlloc::realloc`] as `System` does it, without the byte-by-byte
/// move. `VICTORY_FAST_REALLOC=0` (read once): `System`'s own.
///
/// # Safety
/// The contract of [`GlobalAlloc::realloc`]: `at` was allocated by `System`
/// (or this function) with `layout`, `size` is not zero and does not overflow
/// when rounded up to the alignment.
pub(crate) unsafe fn realloc(at: *mut u8, layout: Layout, size: usize) -> *mut u8 {
    use windows_sys::Win32::System::Memory::{GetProcessHeap, HEAP_REALLOC_IN_PLACE_ONLY, HeapReAlloc};
    if layout.align() > HEAP_ALIGN || size <= layout.size() || !on() {
        // SAFETY: the caller's contract, passed on.
        return unsafe { System.realloc(at, layout, size) };
    }
    // SAFETY: a block of the process heap (`System` takes those for this
    // alignment); in place only, so nothing is copied.
    let grown = unsafe { HeapReAlloc(GetProcessHeap(), HEAP_REALLOC_IN_PLACE_ONLY, at.cast(), size) };
    if !grown.is_null() {
        return grown.cast();
    }
    // SAFETY: same alignment, a size the caller vouches for.
    let new_layout = unsafe { Layout::from_size_align_unchecked(size, layout.align()) };
    // SAFETY: a non-zero size.
    let moved = unsafe { System.alloc(new_layout) };
    if !moved.is_null() {
        // SAFETY: two live blocks, the old one `layout.size()` long, the new
        // one longer; they do not overlap.
        unsafe {
            std::ptr::copy_nonoverlapping(at, moved, layout.size());
            System.dealloc(at, layout);
        }
    }
    moved
}

/// `VICTORY_FAST_REALLOC` is not `0`. Read without allocating (this runs
/// inside the allocator: `std::env` would allocate, and a lazy cell could be
/// entered again from its own initialisation).
fn on() -> bool {
    use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
    use windows_sys::Win32::System::Environment::GetEnvironmentVariableW;
    static ON: AtomicU8 = AtomicU8::new(0); // 0: not read yet, 1: on, 2: off
    match ON.load(Relaxed) {
        1 => true,
        2 => false,
        _ => {
            let name: [u16; 20] = {
                let mut n = [0u16; 20];
                for (i, b) in b"VICTORY_FAST_REALLOC".iter().enumerate() {
                    n[i] = u16::from(*b);
                }
                n
            };
            let mut z = [0u16; 21];
            z[..20].copy_from_slice(&name);
            let mut value = [0u16; 4];
            // SAFETY: a terminated name and a buffer of the length given.
            let n = unsafe { GetEnvironmentVariableW(z.as_ptr(), value.as_mut_ptr(), value.len() as u32) };
            let off = n == 1 && value[0] == u16::from(b'0');
            ON.store(if off { 2 } else { 1 }, Relaxed);
            !off
        }
    }
}

/// The global allocator of builds without `diagnostics` (those count blocks
/// in `crate::copystat` and use [`realloc`] there): `System` with [`realloc`].
#[cfg(not(feature = "diagnostics"))]
struct Plain;

// SAFETY: everything goes to `System`; `realloc` keeps its contract.
#[cfg(not(feature = "diagnostics"))]
unsafe impl GlobalAlloc for Plain {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller's contract, passed on.
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        // SAFETY: the caller's contract, passed on.
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        // SAFETY: the caller's contract, passed on.
        unsafe { System.dealloc(at, layout) }
    }

    unsafe fn realloc(&self, at: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        // SAFETY: the caller's contract, passed on.
        unsafe { realloc(at, layout, size) }
    }
}

#[cfg(not(feature = "diagnostics"))]
#[global_allocator]
static HEAP: Plain = Plain;

#[cfg(test)]
mod tests {
    /// Blocks grown past what fits in place keep their bytes, in both ways.
    #[test]
    fn grown_blocks_keep_their_bytes() {
        let mut held = Vec::new();
        for round in 0..200u32 {
            let mut v: Vec<u32> = (0..round * 37).collect();
            // Something in between, so the next growth cannot stay in place.
            held.push(vec![round as u8; 4096]);
            v.extend(0..5000);
            assert!(v[..(round * 37) as usize].iter().enumerate().all(|(i, &x)| x == i as u32));
            assert_eq!(v.len(), (round * 37 + 5000) as usize);
        }
        assert!(held.iter().enumerate().all(|(i, b)| b.iter().all(|&x| x == i as u8)));
    }
}
