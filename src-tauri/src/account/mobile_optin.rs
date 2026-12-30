//! Local Android account permission, deliberately independent of the selected
//! edition and the stored login. Missing/unreadable/changed-server choices
//! fail closed. No URL can be supplied by the UI.
use std::path::Path;

const MARKER: &str = "account-network-consent";

fn choice(base: &str, enabled: bool) -> String {
    if enabled { format!("enabled-v1\n{base}\n") } else { "disabled-v1\n".into() }
}

pub(super) fn allowed(dir: &Path, base: &str) -> bool {
    let path = dir.join(MARKER);
    // The preference is a tiny record, not account/session storage.
    std::fs::symlink_metadata(&path).is_ok_and(|m| m.is_file() && m.len() <= 4096)
        && std::fs::read_to_string(path).is_ok_and(|raw| raw == choice(base, true))
}

pub(super) fn save(dir: &Path, base: &str, enabled: bool) -> std::io::Result<()> {
    use std::io::Write;
    std::fs::create_dir_all(dir)?;
    let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
    let temporary = dir.join(format!(".account-network-consent-{}-{nonce}.tmp", std::process::id()));
    let option = choice(base, enabled);
    let mut f = std::fs::OpenOptions::new().create_new(true).write(true).open(&temporary)?;
    let result = (|| {
        f.write_all(option.as_bytes())?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&temporary, dir.join(MARKER))
    })();
    if result.is_err() { let _ = std::fs::remove_file(temporary); }
    result
}

/// Serializes a preference change with actual launcher requests. The enabled
/// marker is checked under the same lock as the permit, never just at launch.
pub(super) struct ConsentGate(std::sync::RwLock<()>);
impl ConsentGate {
    pub(super) const fn new() -> Self { Self(std::sync::RwLock::new(())) }
    pub(super) fn permit(&self, dir: &Path, base: &str) -> Option<std::sync::RwLockReadGuard<'_, ()>> {
        let permit = self.0.read().unwrap_or_else(|e| e.into_inner());
        allowed(dir, base).then_some(permit)
    }
    pub(super) fn set(&self, dir: &Path, base: &str, enabled: bool) -> std::io::Result<()> {
        let _exclusive = self.0.write().unwrap_or_else(|e| e.into_inner());
        save(dir, base, enabled)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn missing_corrupt_and_changed_server_fail_closed_and_tokens_stay_intact() {
        let dir = std::env::temp_dir().join(format!("ie-account-consent-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let token = dir.join("account.json");
        std::fs::write(&token, b"synthetic existing session").unwrap();
        let base = "https://example.invalid";
        assert!(!allowed(&dir, base));
        save(&dir, base, true).unwrap();
        assert!(allowed(&dir, base));
        assert!(!allowed(&dir, "https://another.invalid"));
        std::fs::write(dir.join(MARKER), b"enabled-v1\n").unwrap();
        assert!(!allowed(&dir, base));
        save(&dir, base, true).unwrap();
        assert!(allowed(&dir, base));
        save(&dir, base, false).unwrap();
        assert!(!allowed(&dir, base));
        assert_eq!(std::fs::read(token).unwrap(), b"synthetic existing session");
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn disabling_waits_for_current_request_and_rejects_later_permits() {
        use std::{sync::{Arc, mpsc}, time::Duration};
        let dir = std::env::temp_dir().join(format!("ie-account-gate-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let base = "https://example.invalid";
        let gate = Arc::new(ConsentGate::new());
        assert!(gate.permit(&dir, base).is_none());
        gate.set(&dir, base, true).unwrap();
        let permit = gate.permit(&dir, base).unwrap();
        let (entered_tx, entered_rx) = mpsc::channel();
        let (done_tx, done_rx) = mpsc::channel();
        let (other, storage) = (gate.clone(), dir.clone());
        let disabling = std::thread::spawn(move || {
            entered_tx.send(()).unwrap();
            other.set(&storage, base, false).unwrap();
            done_tx.send(()).unwrap();
        });
        entered_rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(done_rx.recv_timeout(Duration::from_millis(100)).is_err());
        drop(permit);
        done_rx.recv_timeout(Duration::from_secs(2)).unwrap();
        disabling.join().unwrap();
        assert!(gate.permit(&dir, base).is_none());
        gate.set(&dir, base, true).unwrap();
        assert!(gate.permit(&dir, base).is_some());
        std::fs::remove_dir_all(dir).unwrap();
    }

}
