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
    // A small block (or one that becomes small): its class's whole size either
    // way ([`alloc`]); one that stays in its class stays where it is.
    let old_class = class_of(layout.size(), layout.align());
    let new_class = class_of(size, layout.align());
    if old_class.is_some() || new_class.is_some() {
        if let (Some((a, _)), Some((b, _))) = (old_class, new_class)
            && a == b
        {
            return at;
        }
        // SAFETY: a non-zero size, the layout's alignment.
        let new_layout = unsafe { Layout::from_size_align_unchecked(size, layout.align()) };
        // SAFETY: as `alloc`, then the old block's bytes (as many as both
        // hold) and the old block given back.
        unsafe {
            let moved = alloc(new_layout);
            if !moved.is_null() {
                std::ptr::copy_nonoverlapping(at, moved, layout.size().min(size));
                dealloc(at, layout);
            }
            return moved;
        }
    }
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

/// Small blocks kept for reuse, in front of the process heap
/// (`VICTORY_SMALL_CACHE=0`: none). Under Wine every `HeapAlloc` and
/// `HeapFree` goes through ntdll's heap (`heap_allocate_block`, its free
/// lists and locks): 18% of the thread that lands flights, 13% of the heaps'
/// records thread, 8% of the submitting thread, in a drive through the city
/// (profile perfcity, 2026-11-29).
///
/// Blocks of up to [`SMALL`] bytes (alignment 16 or less) come in classes of
/// 16 bytes; every such block is made with its class's whole size (also when
/// grown or shrunk, [`realloc`]), so one taken from a class's list holds what
/// the class promises. The lists are 16 stripes, each behind a lock of one
/// word that is only tried (taken: the heap is asked as before), picked by the
/// thread's id; a thread that ends leaves nothing behind.
const SMALL: usize = 1024;
const CLASSES: usize = SMALL / 16;
const PER_CLASS: usize = 32;
const STRIPES: usize = 16;

struct Stripe {
    lock: std::sync::atomic::AtomicBool,
    lists: std::cell::UnsafeCell<([u8; CLASSES], [[usize; PER_CLASS]; CLASSES])>,
}

// SAFETY: `lists` is touched only by the holder of `lock`.
unsafe impl Sync for Stripe {}

static CACHE: [Stripe; STRIPES] = [const {
    Stripe {
        lock: std::sync::atomic::AtomicBool::new(false),
        lists: std::cell::UnsafeCell::new(([0; CLASSES], [[0; PER_CLASS]; CLASSES])),
    }
}; STRIPES];

/// The class of a small block of `size` bytes and alignment `align`, if it is
/// one, and the bytes its blocks are made with.
#[inline]
fn class_of(size: usize, align: usize) -> Option<(usize, usize)> {
    (size != 0 && size <= SMALL && align <= HEAP_ALIGN && cache_on()).then(|| {
        let class = (size - 1) / 16;
        (class, (class + 1) * 16)
    })
}

#[inline]
fn stripe() -> &'static Stripe {
    // The thread's id, from its TEB (`ClientId.UniqueThread`).
    let id: usize;
    // SAFETY: gs holds the TEB on x86-64 Windows (and under Wine).
    unsafe { std::arch::asm!("mov {}, gs:[0x48]", out(reg) id, options(nostack, readonly, preserves_flags)) };
    &CACHE[(id >> 2) % STRIPES]
}

/// A cached block of `class`, if one is there and the stripe is free.
#[inline]
fn take(class: usize) -> Option<*mut u8> {
    use std::sync::atomic::Ordering::{Acquire, Release};
    let stripe = stripe();
    if stripe.lock.swap(true, Acquire) {
        return None;
    }
    // SAFETY: the stripe's lock is held.
    let lists = unsafe { &mut *stripe.lists.get() };
    let n = lists.0[class] as usize;
    let got = (n > 0).then(|| {
        lists.0[class] -= 1;
        lists.1[class][n - 1] as *mut u8
    });
    stripe.lock.store(false, Release);
    got
}

/// Keeps a block of `class`; whether it was kept.
#[inline]
fn keep(class: usize, at: *mut u8) -> bool {
    use std::sync::atomic::Ordering::{Acquire, Release};
    let stripe = stripe();
    if stripe.lock.swap(true, Acquire) {
        return false;
    }
    // SAFETY: the stripe's lock is held.
    let lists = unsafe { &mut *stripe.lists.get() };
    let n = lists.0[class] as usize;
    let kept = n < PER_CLASS;
    if kept {
        lists.1[class][n] = at as usize;
        lists.0[class] += 1;
    }
    stripe.lock.store(false, Release);
    kept
}

/// [`GlobalAlloc::alloc`] with the small-block cache.
///
/// # Safety
/// The contract of [`GlobalAlloc::alloc`].
#[inline]
pub(crate) unsafe fn alloc(layout: Layout) -> *mut u8 {
    match class_of(layout.size(), layout.align()) {
        Some((class, bytes)) => match take(class) {
            Some(at) => at,
            // SAFETY: a non-zero size, the layout's alignment.
            None => unsafe { System.alloc(Layout::from_size_align_unchecked(bytes, layout.align())) },
        },
        // SAFETY: the caller's contract, passed on.
        None => unsafe { System.alloc(layout) },
    }
}

/// [`GlobalAlloc::alloc_zeroed`] with the small-block cache.
///
/// # Safety
/// The contract of [`GlobalAlloc::alloc_zeroed`].
#[inline]
pub(crate) unsafe fn alloc_zeroed(layout: Layout) -> *mut u8 {
    match class_of(layout.size(), layout.align()) {
        Some((class, bytes)) => match take(class) {
            Some(at) => {
                // SAFETY: a block of at least the layout's size.
                unsafe { std::ptr::write_bytes(at, 0, layout.size()) };
                at
            }
            // SAFETY: a non-zero size, the layout's alignment.
            None => unsafe { System.alloc_zeroed(Layout::from_size_align_unchecked(bytes, layout.align())) },
        },
        // SAFETY: the caller's contract, passed on.
        None => unsafe { System.alloc_zeroed(layout) },
    }
}

/// [`GlobalAlloc::dealloc`] with the small-block cache.
///
/// # Safety
/// The contract of [`GlobalAlloc::dealloc`].
#[inline]
pub(crate) unsafe fn dealloc(at: *mut u8, layout: Layout) {
    if let Some((class, _)) = class_of(layout.size(), layout.align())
        && keep(class, at)
    {
        return;
    }
    // SAFETY: the caller's contract, passed on (`System` frees heap blocks
    // of this alignment whatever their size).
    unsafe { System.dealloc(at, layout) }
}

/// `VICTORY_SMALL_CACHE` is not `0` (read as [`on`] reads its switch).
#[inline]
fn cache_on() -> bool {
    use std::sync::atomic::{AtomicU8, Ordering::Relaxed};
    static ON: AtomicU8 = AtomicU8::new(0);
    match ON.load(Relaxed) {
        1 => true,
        2 => false,
        _ => {
            let off = env_is_zero(b"VICTORY_SMALL_CACHE");
            ON.store(if off { 2 } else { 1 }, Relaxed);
            !off
        }
    }
}

/// Whether the environment variable `name` is `0`, read without allocating.
fn env_is_zero(name: &[u8]) -> bool {
    use windows_sys::Win32::System::Environment::GetEnvironmentVariableW;
    let mut z = [0u16; 64];
    for (i, b) in name.iter().take(63).enumerate() {
        z[i] = u16::from(*b);
    }
    let mut value = [0u16; 4];
    // SAFETY: a terminated name and a buffer of the length given.
    let n = unsafe { GetEnvironmentVariableW(z.as_ptr(), value.as_mut_ptr(), value.len() as u32) };
    n == 1 && value[0] == u16::from(b'0')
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
    /// Small blocks from the cache hold their class's bytes, keep their bytes
    /// through growing and shrinking across classes, and threads sharing the
    /// stripes see no block twice.
    #[test]
    fn small_blocks_are_whole_and_never_shared() {
        use std::alloc::{GlobalAlloc, Layout};
        let threads: Vec<_> = (0..8u8)
            .map(|t| {
                std::thread::spawn(move || {
                    let mut live: Vec<(*mut u8, usize, u8)> = Vec::new();
                    for round in 0..20_000usize {
                        let size = 1 + (round * 37 + usize::from(t) * 101) % 1500;
                        let layout = Layout::from_size_align(size, 8).unwrap();
                        // SAFETY: a non-zero size.
                        let at = unsafe { super::alloc(layout) };
                        assert!(!at.is_null());
                        let mark = (round as u8) ^ t;
                        // SAFETY: the block holds `size` bytes (and its class's).
                        unsafe { std::ptr::write_bytes(at, mark, size.next_multiple_of(16).min(if size <= 1024 { size.next_multiple_of(16) } else { size })) };
                        live.push((at, size, mark));
                        if live.len() > 64 {
                            let (at, size, mark) = live.swap_remove(round % live.len());
                            // SAFETY: as made above, untouched by others.
                            unsafe {
                                assert!(std::slice::from_raw_parts(at, size).iter().all(|&b| b == mark), "a block was shared");
                                let grown = super::realloc(at, Layout::from_size_align(size, 8).unwrap(), size * 2 + 1);
                                assert!(std::slice::from_raw_parts(grown, size).iter().all(|&b| b == mark));
                                let shrunk = super::realloc(grown, Layout::from_size_align(size * 2 + 1, 8).unwrap(), (size / 3).max(1));
                                assert!(std::slice::from_raw_parts(shrunk, (size / 3).max(1)).iter().all(|&b| b == mark));
                                super::dealloc(shrunk, Layout::from_size_align((size / 3).max(1), 8).unwrap());
                            }
                        }
                    }
                    for (at, size, _) in live {
                        // SAFETY: as made above.
                        unsafe { super::dealloc(at, Layout::from_size_align(size, 8).unwrap()) };
                    }
                    let _ = std::alloc::System;
                    let _: Option<&dyn GlobalAlloc> = None;
                })
            })
            .collect();
        for t in threads {
            t.join().unwrap();
        }
    }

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
