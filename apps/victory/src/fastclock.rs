//! `QueryPerformanceCounter` for this executable's own code, under Wine.
//!
//! Wine reads the clock with `rdtscp`, which waits for every instruction
//! before it to finish. Our timing (`Instant::now`, the diagnostics' marks
//! and counters) calls it millions of times a second: 7,435 samples of a
//! 20 s profile of a drive through the city (2026-11-28), 0.4 of a hardware
//! thread, on a machine whose 16 threads were 71% busy.
//!
//! This one reads `rdtsc` (no wait) and maps it linearly onto Wine's
//! counter, calibrated at the start: Wine's counter is itself a linear
//! scale of the same time-stamp counter, so the two agree (same units, same
//! origin) to well under a millisecond an hour. Only this executable's import
//! table is changed; the title, Wine, vkd3d-proton and the driver keep
//! Wine's. `VICTORY_FAST_CLOCK=0` leaves it alone.

use std::sync::atomic::{AtomicI64, AtomicU64, Ordering::Relaxed};

/// Wine's counter at the calibration, the TSC then, and counter ticks per
/// TSC tick as a 32.32 fixed-point number.
static QPC_BASE: AtomicI64 = AtomicI64::new(0);
static TSC_BASE: AtomicU64 = AtomicU64::new(0);
static RATE: AtomicU64 = AtomicU64::new(0);

type Qpc = unsafe extern "system" fn(*mut i64) -> i32;

unsafe extern "system" {
    fn QueryPerformanceCounter(out: *mut i64) -> i32;
}

fn wine_qpc() -> i64 {
    let mut v = 0;
    // SAFETY: a valid out pointer.
    unsafe { QueryPerformanceCounter(&mut v) };
    v
}

fn tsc() -> u64 {
    // SAFETY: plain instruction; the TSC is invariant and synchronised
    // across cores on this machine (Wine's own counter relies on it too).
    unsafe { core::arch::x86_64::_rdtsc() }
}

unsafe extern "system" fn fast_qpc(out: *mut i64) -> i32 {
    let ticks = tsc().wrapping_sub(TSC_BASE.load(Relaxed));
    let scaled = ((u128::from(ticks) * u128::from(RATE.load(Relaxed))) >> 32) as i64;
    // SAFETY: the caller's out pointer.
    unsafe { *out = QPC_BASE.load(Relaxed) + scaled };
    1
}

/// Calibrates and patches this executable's imports of
/// `QueryPerformanceCounter`. Call once, first thing in `main`, under Wine.
pub(crate) fn install() {
    if std::env::var("VICTORY_FAST_CLOCK").is_ok_and(|v| v.trim() == "0") {
        return;
    }
    // Two pairs 200 ms apart: the rate from their differences.
    let (q0, t0) = (wine_qpc(), tsc());
    std::thread::sleep(std::time::Duration::from_millis(200));
    let (q1, t1) = (wine_qpc(), tsc());
    let (dq, dt) = ((q1 - q0) as u128, u128::from(t1.wrapping_sub(t0)));
    if dq == 0 || dt == 0 {
        return;
    }
    RATE.store(((dq << 32) / dt) as u64, Relaxed);
    QPC_BASE.store(q1, Relaxed);
    TSC_BASE.store(t1, Relaxed);
    // Check: the two agree right now.
    let mut ours = 0;
    // SAFETY: a valid out pointer.
    unsafe { fast_qpc(&mut ours) };
    let off = (ours - wine_qpc()).abs();
    if off > 1000 {
        eprintln!("victory: fast clock off by {off} ticks after calibration: not used");
        return;
    }
    let patched = patch_imports(b"QueryPerformanceCounter", fast_qpc as Qpc as usize);
    if patched == 0 {
        eprintln!("victory: fast clock: no import of QueryPerformanceCounter found");
    }
}

/// Points every import named `name` in this executable's import table at
/// `to`; how many it changed.
fn patch_imports(name: &[u8], to: usize) -> usize {
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::System::Memory::{PAGE_READWRITE, VirtualProtect};
    // SAFETY: our own image's headers, read as the PE format lays them out.
    unsafe {
        let base = GetModuleHandleW(std::ptr::null()) as usize;
        let at = |off: usize| base + off;
        let read32 = |off: usize| (at(off) as *const u32).read_unaligned() as usize;
        let pe = read32(0x3c);
        // Optional header at pe+24; PE32+ data directory 1 (imports) at +120.
        let imports = read32(pe + 24 + 120);
        if imports == 0 {
            return 0;
        }
        let mut changed = 0;
        let mut desc = imports;
        loop {
            let (lookup, thunks) = (read32(desc), read32(desc + 16));
            if read32(desc + 12) == 0 {
                break; // the terminating descriptor (no DLL name)
            }
            let lookup = if lookup != 0 { lookup } else { thunks };
            let mut i = 0;
            loop {
                let entry = (at(lookup + i * 8) as *const u64).read_unaligned();
                if entry == 0 {
                    break;
                }
                if entry >> 63 == 0 {
                    // By name: hint (2 bytes), then the name.
                    let name_at = at(entry as usize + 2) as *const u8;
                    let found = std::ffi::CStr::from_ptr(name_at.cast()).to_bytes();
                    if found == name {
                        let slot = at(thunks + i * 8) as *mut usize;
                        let mut old = 0;
                        if VirtualProtect(slot.cast(), 8, PAGE_READWRITE, &mut old) != 0 {
                            slot.write_unaligned(to);
                            VirtualProtect(slot.cast(), 8, old, &mut old);
                            changed += 1;
                        }
                    }
                }
                i += 1;
            }
            desc += 20;
        }
        changed
    }
}
