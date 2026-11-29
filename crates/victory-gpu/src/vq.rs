//! `VirtualQuery` with a count of the calls by source line (diagnostics
//! builds): under Wine each call takes the process-wide `virtual_mutex`,
//! and the submitting thread slept on it ~6,000 times a second in the intro
//! (perf context switches, 2026-11-29). The line: `vq: VirtualQuery calls`.

use windows_sys::Win32::System::Memory::{MEMORY_BASIC_INFORMATION, VirtualQuery};

/// `VirtualQuery(at, info, size_of(info))`.
#[track_caller]
#[inline]
pub(crate) fn query(at: *const core::ffi::c_void, info: &mut MEMORY_BASIC_INFORMATION) -> usize {
    #[cfg(feature = "diagnostics")]
    note(std::panic::Location::caller());
    // SAFETY: a valid out pointer of the right size.
    unsafe { VirtualQuery(at, info, size_of_val(info)) }
}

#[cfg(feature = "diagnostics")]
const SITES: usize = 64;
#[cfg(feature = "diagnostics")]
static SITE: [std::sync::atomic::AtomicUsize; SITES] = [const { std::sync::atomic::AtomicUsize::new(0) }; SITES];
#[cfg(feature = "diagnostics")]
static COUNT: [std::sync::atomic::AtomicU64; SITES] = [const { std::sync::atomic::AtomicU64::new(0) }; SITES];

#[cfg(feature = "diagnostics")]
fn note(at: &'static std::panic::Location<'static>) {
    use std::sync::atomic::Ordering::Relaxed;
    let key = std::ptr::from_ref(at) as usize;
    let mut i = (key >> 4) % SITES;
    for _ in 0..SITES {
        let was = SITE[i].load(Relaxed);
        let mine = was == key
            || (was == 0 && SITE[i].compare_exchange(0, key, Relaxed, Relaxed).map_or_else(|now| now == key, |_| true));
        if mine {
            COUNT[i].fetch_add(1, Relaxed);
            return;
        }
        i = (i + 1) % SITES;
    }
}

/// The calls since the last line, by place, most first (for the 5 s lines).
#[cfg(feature = "diagnostics")]
pub(crate) fn line(seconds: f64) -> String {
    use std::sync::atomic::Ordering::Relaxed;
    let mut all: Vec<(u64, String)> = (0..SITES)
        .filter_map(|i| {
            let key = SITE[i].load(Relaxed);
            let n = COUNT[i].swap(0, Relaxed);
            (key != 0 && n > 0).then(|| {
                // SAFETY: a `&'static Location` stored above.
                let at = unsafe { &*(key as *const std::panic::Location<'static>) };
                (n, format!("{}:{}", at.file().rsplit(['/', '\\']).next().unwrap_or(""), at.line()))
            })
        })
        .collect();
    all.sort_unstable_by(|a, b| b.0.cmp(&a.0));
    let parts: Vec<String> = all.iter().take(8).map(|(n, at)| format!("{at} {:.0}/s", *n as f64 / seconds)).collect();
    format!("VirtualQuery calls by place: {}", parts.join(", "))
}
