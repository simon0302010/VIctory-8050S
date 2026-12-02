//! Diagnostics: a timeline of a few frames. `VICTORY_TIMELINE=<file>` writes
//! one, from the first present after `VICTORY_TIMELINE_AT` seconds (60) on
//! and for `VICTORY_TIMELINE_FRAMES` frames (3);
//! `VICTORY_TIMELINE=<from s>[+<from s>..],<frames>,<file>` one for each of
//! the times (each in a file of its own, the second in its name): a Chrome trace (JSON, for
//! `chrome://tracing` or Perfetto) and beside it a text summary (`.txt`)
//! with the chain of work and waits each frame's present came out of.
//!
//! What is recorded while it runs, by every thread:
//! - spans of ours ([`span`]): the title's calls, the submitting thread's
//!   stages, the relay's, the pools' jobs, texture and streaming work;
//! - waits and the wake-ups that end them ([`hooks`]): the functions the
//!   title's threads wait with (its imports are bound to wrappers) and those
//!   our own code does (the entries of our own import table: every contended
//!   lock, condition and park of the standard library is a `WaitOnAddress`),
//!   each with the thread that woke it and where it waited;
//! - kernel calls on the address space that took long;
//! - the card: when each submission began and ended on it (timestamps).
//!
//! `VICTORY_PROTECT_TRACE=1` independently wraps `VirtualProtect` and logs
//! five-second source totals for title calls, our guard paths, and guard-lock
//! waits. The lock-wait field measures our guard locks only; it is off by
//! default.
//!
//! Without either variable nothing is wrapped and a span is one load of a
//! flag; a build without `diagnostics` has nothing of it.

#[cfg(all(windows, feature = "diagnostics"))]
mod hooks;
#[cfg(all(windows, feature = "diagnostics"))]
mod record;
#[cfg(all(windows, feature = "diagnostics"))]
mod report;

#[cfg(all(windows, feature = "diagnostics"))]
pub use hooks::import;
#[cfg(all(windows, feature = "diagnostics"))]
pub use record::{Span, span};
#[cfg(all(windows, feature = "diagnostics"))]
pub(crate) use record::{called, card_wait, on, polled, presented, sent, ticks, title_thread, told};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(usize)]
#[allow(dead_code)]
pub(crate) enum ProtectSource {
    Title,
    OtherOwn,
    Guard,
    Alias,
    Unguard,
    Restore,
    KernelGuard,
    GuardLock,
}

#[cfg(all(windows, feature = "diagnostics"))]
pub(crate) use hooks::ProtectScope;

#[cfg(not(all(windows, feature = "diagnostics")))]
pub(crate) struct ProtectScope;

#[cfg(all(windows, feature = "diagnostics"))]
#[inline(always)]
pub(crate) fn protect_scope(source: ProtectSource) -> ProtectScope {
    hooks::protect_scope(source)
}

#[cfg(not(all(windows, feature = "diagnostics")))]
#[inline(always)]
pub(crate) fn protect_scope(_source: ProtectSource) -> ProtectScope {
    ProtectScope
}

#[cfg(all(windows, feature = "diagnostics"))]
#[inline(always)]
pub(crate) fn protection_lock_wait(waited: std::time::Duration) {
    hooks::protection_lock_wait(waited);
}

#[cfg(not(all(windows, feature = "diagnostics")))]
#[inline(always)]
pub(crate) fn protection_lock_wait(_waited: std::time::Duration) {}

#[cfg(all(windows, feature = "diagnostics"))]
pub(crate) fn protection_stats_line() {
    hooks::protection_stats_line();
}

#[cfg(not(all(windows, feature = "diagnostics")))]
#[inline(always)]
#[allow(dead_code)]
pub(crate) fn protection_stats_line() {}

/// A span of ours: from where it is made until it is dropped.
#[cfg(not(all(windows, feature = "diagnostics")))]
pub struct Span;

#[cfg(not(all(windows, feature = "diagnostics")))]
impl Span {
    /// The span ends here and another begins.
    #[inline(always)]
    pub fn next(&mut self, _name: &'static str) {}

    /// The span ends here.
    #[inline(always)]
    pub fn end(self) {}
}

/// A span named `name`.
#[cfg(not(all(windows, feature = "diagnostics")))]
#[inline(always)]
pub fn span(_name: &'static str) -> Span {
    Span
}
