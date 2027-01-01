//! Preparation-specific state, independent of the OPS preparation reservation
//! which is also used for other short exclusive operations.

use std::time::Instant;

#[derive(Clone, Debug)]
pub(super) struct Snapshot<S, D> {
    pub id: Option<u64>,
    pub running: bool,
    pub cancelling: bool,
    pub unknown: bool,
    pub step: Option<S>,
    pub detected: Option<String>,
    pub terminal: Option<D>,
    pub elapsed_ms: Option<u64>,
    pub observed_only: bool,
}

pub(super) struct Tracker<S, D> {
    next: u64,
    running: bool,
    cancelling: bool,
    unknown: bool,
    step: Option<S>,
    detected: Option<String>,
    terminal: Option<D>,
    start: Option<Instant>,
    elapsed_ms: Option<u64>,
    observed_only: bool,
}

#[cfg_attr(not(target_os = "android"), allow(dead_code))] // the phone only
impl<S: Clone, D: Clone> Tracker<S, D> {
    pub const fn new() -> Self {
        Self { next: 0, running: false, cancelling: false, unknown: false, step: None, detected: None,
            terminal: None, start: None, elapsed_ms: None, observed_only: false }
    }
    pub fn begin(&mut self, observed_only: bool) -> Option<u64> {
        // Only the owner of the actual exclusive preparation guard calls begin().
        // Defend the journal itself against a second reservation as well.
        if self.running { return None; }
        self.next = self.next.checked_add(1)?;
        self.running = true;
        self.cancelling = false;
        self.unknown = false;
        self.step = None;
        self.detected = None;
        self.terminal = None;
        self.start = Some(Instant::now());
        self.elapsed_ms = None;
        self.observed_only = observed_only;
        Some(self.next)
    }
    fn matches(&self, id: u64) -> bool { self.running && self.next == id }
    pub fn active(&self) -> bool { self.running }
    pub fn sequence(&self) -> u64 { self.next }
    pub fn report(&mut self, id: u64, step: Option<S>, detected: Option<String>) -> bool {
        if !self.matches(id) { return false; }
        if let Some(step) = step { self.step = Some(step); }
        if let Some(code) = detected { self.detected = Some(code); }
        self.unknown = false;
        true
    }
    pub fn unknown(&mut self, id: u64) {
        if self.matches(id) { self.unknown = true; }
    }
    pub fn cancel(&mut self, id: Option<u64>) -> bool {
        if !self.running || id.is_some_and(|id| id != self.next) { return false; }
        self.cancelling = true;
        true
    }
    pub fn finish(&mut self, id: u64, terminal: D) -> bool {
        if !self.matches(id) { return false; }
        self.elapsed_ms = self.elapsed();
        self.start = None;
        self.running = false;
        self.cancelling = false;
        self.unknown = false;
        self.terminal = Some(terminal);
        true
    }
    fn elapsed(&self) -> Option<u64> {
        self.start.map(|s| s.elapsed().as_millis().min(u64::MAX as u128) as u64).or(self.elapsed_ms)
    }
    pub fn snapshot(&self) -> Snapshot<S, D> {
        Snapshot {
            id: (self.next != 0).then_some(self.next), running: self.running, cancelling: self.cancelling,
            unknown: self.unknown, step: self.step.clone(), detected: self.detected.clone(),
            terminal: self.terminal.clone(), elapsed_ms: self.elapsed(), observed_only: self.observed_only,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(not(target_os = "android"), allow(dead_code))] // the phone only
pub(super) enum NativeState { Running, Idle, Unknown }

/// The Android service owns an independent POSIX record lock. A lost
/// plugin/status response or a still-held lease is not evidence of exit.
#[cfg_attr(not(target_os = "android"), allow(dead_code))] // the phone only
pub(super) fn native_state(reported_running: Option<bool>, lease_active: Option<bool>) -> NativeState {
    match (reported_running, lease_active) {
        (Some(true), _) => NativeState::Running,
        (Some(false), Some(false)) => NativeState::Idle,
        _ => NativeState::Unknown,
    }
}

/// Native result codes are independent of weighted progress and may signal an
/// Android process that stopped without confirming the output.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(not(target_os = "android"), allow(dead_code))] // the phone only
pub(super) enum NativeEnd { Ready, Stopped, Interrupted, UnknownCartridge, DiskFull, KitTooOld, LocalFileRequired, Failed }

#[cfg_attr(not(target_os = "android"), allow(dead_code))] // the phone only
pub(super) fn native_end(code: i32, observed_running: bool, cancelling: bool) -> NativeEnd {
    if code == 0 && observed_running { return NativeEnd::Ready; }
    if code == 2 || cancelling { return NativeEnd::Stopped; }
    match code {
        -1 | 0 => NativeEnd::Interrupted,
        3 => NativeEnd::UnknownCartridge,
        4 => NativeEnd::DiskFull,
        5 => NativeEnd::KitTooOld,
        6 => NativeEnd::LocalFileRequired,
        _ => NativeEnd::Failed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unrelated_operations_and_stale_events_do_not_change_preparation() {
        let mut t = Tracker::<u8, &'static str>::new();
        assert!(!t.active() && t.snapshot().id.is_none());
        assert!(!t.cancel(None)); // no real preparation even if another OPS is busy
        let first = t.begin(false).unwrap();
        assert_eq!(t.begin(false), None);
        assert!(t.report(first, Some(15), Some("BEEF".into())));
        assert!(t.finish(first, "ok"));
        let second = t.begin(true).unwrap();
        assert_ne!(first, second);
        assert!(!t.report(first, Some(99), None));
        assert!(!t.finish(first, "stale"));
        assert!(!t.cancel(Some(first)));
        let now = t.snapshot();
        assert!(now.running && now.observed_only);
        assert!(now.step.is_none() && now.detected.is_none() && now.terminal.is_none());
    }
    #[test]
    fn cancellation_and_terminal_status_survive_missed_events() {
        let mut t = Tracker::<u8, &'static str>::new();
        let id = t.begin(false).unwrap();
        t.report(id, Some(4), Some("BEBF".into()));
        assert!(t.cancel(Some(id)));
        t.unknown(id);
        assert!(t.snapshot().running && t.snapshot().unknown && t.snapshot().cancelling);
        t.report(id, Some(5), None);
        assert!(!t.snapshot().unknown && t.snapshot().cancelling);
        assert!(t.finish(id, "stopped"));
        let done = t.snapshot();
        assert!(!done.running && !done.cancelling);
        assert_eq!(done.id, Some(id));
        assert_eq!(done.terminal, Some("stopped"));
        assert_eq!(done.detected.as_deref(), Some("BEBF"));
        assert!(done.elapsed_ms.is_some());
    }
    #[test]
    fn lost_status_or_held_native_lease_never_proves_completion() {
        use NativeState::*;
        assert_eq!(native_state(None, Some(false)), Unknown);
        assert_eq!(native_state(None, Some(true)), Unknown);
        assert_eq!(native_state(Some(false), Some(true)), Unknown);
        assert_eq!(native_state(Some(false), None), Unknown);
        assert_eq!(native_state(Some(true), Some(false)), Running);
        assert_eq!(native_state(Some(false), Some(false)), Idle);
    }
    #[test]
    fn native_interruption_disk_space_and_cancellation_are_not_success() {
        use NativeEnd::*;
        assert_eq!(native_end(0, true, false), Ready);
        assert_eq!(native_end(0, false, false), Interrupted);
        assert_eq!(native_end(-1, true, false), Interrupted);
        assert_eq!(native_end(2, true, false), Stopped);
        assert_eq!(native_end(-1, true, true), Stopped);
        assert_eq!(native_end(3, true, false), UnknownCartridge);
        assert_eq!(native_end(4, true, false), DiskFull);
        assert_eq!(native_end(5, true, false), KitTooOld);
        assert_eq!(native_end(6, true, false), LocalFileRequired);
    }

}
