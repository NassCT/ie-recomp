//! A user-confirmed close may bypass the online save warning once, not for future sessions.

use std::sync::atomic::{AtomicBool, Ordering};

pub(crate) struct OnlineCloseGate { approved: AtomicBool }

impl OnlineCloseGate {
    pub(crate) const fn new() -> Self { Self { approved: AtomicBool::new(false) } }
    pub(crate) fn approve_once(&self) { self.approved.store(true, Ordering::SeqCst); }
    pub(crate) fn cancel_approval(&self) { self.approved.store(false, Ordering::SeqCst); }
    pub(crate) fn should_hold(&self, online_save_owned: bool) -> bool {
        let approved = self.approved.swap(false, Ordering::SeqCst);
        online_save_owned && !approved
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn solo_or_finished_online_can_close_and_active_online_requires_confirmation() {
        let gate = OnlineCloseGate::new();
        assert!(!gate.should_hold(false));
        assert!(gate.should_hold(true));
        assert!(gate.should_hold(true));
        gate.approve_once();
        assert!(!gate.should_hold(true));
        assert!(gate.should_hold(true), "the next session cannot inherit approval");
    }

    #[test]
    fn failed_close_or_already_completed_upload_cannot_leave_later_approval() {
        let gate = OnlineCloseGate::new();
        gate.approve_once(); gate.cancel_approval();
        assert!(gate.should_hold(true));
        gate.approve_once();
        assert!(!gate.should_hold(false));
        assert!(gate.should_hold(true));
    }
}
