//! The Android module (preview).

use super::*;

#[tauri::command]
pub(crate) async fn android_status() -> android::Status {
    tauri::async_runtime::spawn_blocking(|| {
        let d = dirs();
        android::status(&d, prepare::Sdk::open(prepare::sdk_dir(&d)).as_ref(), OPS.android.busy())
    })
    .await
    .unwrap_or(android::Status {
        game_ready: false,
        addon: false,
        accepted: false,
        ndk_installed: false,
        ndk_size: 0,
        module: None,
        running: false,
    })
}

/// The NDK's licence, to show to the player before anything of the NDK is downloaded (the kit's
/// Android add-on is downloaded first if needed: it holds the text).
#[tauri::command]
pub(crate) async fn android_licence() -> Result<String, String> {
    tauri::async_runtime::spawn_blocking(|| {
        let d = dirs();
        let sdk = prepare::Sdk::open(prepare::sdk_dir(&d)).ok_or(fail("prepare.noKit"))?;
        android::licence(&d, &sdk)
    })
    .await
    .map_err(|e| e.to_string())?
}

/// The player pressed "I accept" under the licence's text.
#[tauri::command]
pub(crate) fn android_accept_licence() -> Result<(), String> {
    android::accept_licence(&dirs())
}

/// The end of the build, sent with `android-done`: the `.iemod` module path when it succeeded.
#[derive(serde::Serialize, Clone)]
pub(crate) struct AndroidDone {
    pub(crate) ok: bool,
    pub(crate) error: Option<String>,
    pub(crate) cancelled: bool,
    pub(crate) module: Option<String>,
}

/// Builds the `.iemod` game module of the version played. Sends `android-step` at each step, then `android-done`.
#[tauri::command]
pub(crate) fn android_build(app: tauri::AppHandle) -> Result<(), String> {
    OPS.check_idle("prepare.closeGame", "prepare.wait").map_err(fail)?;
    if phone::busy() { return Err(fail("prepare.wait").into()); }
    let sdk = prepare::Sdk::open(prepare::sdk_dir(&dirs())).ok_or(fail("prepare.noKit"))?;
    let job = OPS.start_android().map_err(fail)?;
    std::thread::spawn(move || {
        let _job = job;
        let emitter = app.clone();
        let report = move |s: prepare::Step| {
            let _ = emitter.emit("android-step", s);
        };
        let d = dirs();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| android::build(&d, &sdk, &report, &OPS.android.cancel)))
            .unwrap_or_else(|_| Err(fail("prepare.crashed").into()));
        let cancelled = result.as_ref().err().is_some_and(|e| prepare::is_cancelled(e));
        drop(_job);
        let (module, error) = match result {
            Ok(p) => (Some(p.display().to_string()), None),
            Err(e) => (None, Some(e)),
        };
        let _ = app.emit("android-done", AndroidDone { ok: module.is_some(), error, cancelled, module });
    });
    Ok(())
}

#[tauri::command]
pub(crate) fn android_cancel() -> bool {
    OPS.android.request_cancel()
}

/// Only the game the player selected is offered. The QR secret stays in the window, not in logs.
mod phone {
    use super::*;
    use crate::phone_send::{Event, Offer};
    use std::sync::{Arc, Mutex};
    use std::sync::atomic::{AtomicU64, Ordering};

    #[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
    #[serde(rename_all = "camelCase")]
    enum Phase { Waiting, Connected, Sending, Checking, Installed, Expired }

    #[derive(Clone, serde::Serialize)]
    #[serde(rename_all = "camelCase")]
    pub(crate) struct Transfer {
        id: u64,
        title: String,
        size: u64,
        sent: u64,
        phase: Phase,
        qr_svg: Option<String>,
    }

    impl Transfer {
        fn event(&mut self, event: Event) {
            if matches!(self.phase, Phase::Installed | Phase::Expired) { return; }
            match event {
                Event::Connected => { self.phase = Phase::Connected; self.qr_svg = None; }
                Event::Progress { sent, .. } => {
                    self.sent = sent.min(self.size);
                    self.phase = Phase::Sending;
                }
                Event::Sent { .. } => {
                    self.sent = self.size;
                    self.phase = Phase::Checking;
                }
                Event::Installed { .. } => {
                    self.sent = self.size;
                    self.phase = Phase::Installed;
                    self.qr_svg = None;
                }
            }
        }

        fn expire(&mut self) {
            if self.phase != Phase::Installed {
                self.phase = Phase::Expired;
                self.qr_svg = None;
            }
        }
    }

    struct Session {
        offer: Option<Offer>,
        progress: Arc<Mutex<Transfer>>,
    }

    fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
        mutex.lock().unwrap_or_else(|e| e.into_inner())
    }

    impl Session {
        fn snapshot(&mut self) -> Transfer {
            let mut state = lock(&self.progress);
            if state.phase == Phase::Installed {
                self.offer.take();
            } else if self.offer.as_ref().is_none_or(Offer::over) {
                state.expire();
                self.offer.take();
            }
            state.clone()
        }
    }

    static ACTIVE: Mutex<Option<Session>> = Mutex::new(None);
    static NEXT: AtomicU64 = AtomicU64::new(1);

    pub(super) fn busy() -> bool {
        lock(&ACTIVE).as_mut().is_some_and(|s| {
            s.snapshot();
            s.offer.is_some()
        })
    }

    pub(super) fn start() -> Result<Transfer, String> {
        let d = dirs();
        let v = game::version();
        let sdk = prepare::Sdk::open(prepare::sdk_dir(&d)).map(|k| k.for_version(v));
        let path = android::module_path(&d, v);
        let sdk3ds = v.is_3ds().then(|| crate::prepare_3ds::Sdk3ds::open(crate::prepare_3ds::sdk_dir(&d))).flatten();
        let version = if v.is_3ds() { sdk3ds.as_ref().map(|k| k.version.as_str()) } else { sdk.as_ref().map(|k| k.version.as_str()) };
        let items: Vec<_> = crate::phone_send::modules(&android::output_dir(&d), version)
            .into_iter().filter(|item| item.path == path).collect();
        let item = items.first().ok_or_else(|| fail("android.noModule"))?;
        let mut active = lock(&ACTIVE);
        if active.as_mut().is_some_and(|s| { s.snapshot(); s.offer.is_some() }) {
            return Err(fail("prepare.wait").into());
        }
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let progress = Arc::new(Mutex::new(Transfer {
            id, title: item.title.clone(), size: item.size, sent: 0, phase: Phase::Waiting, qr_svg: None,
        }));
        let affected = progress.clone();
        let offer = Offer::open(items, Arc::new(move |event| lock(&affected).event(event)))?;
        lock(&progress).qr_svg = Some(offer.svg()?);
        let mut session = Session { offer: Some(offer), progress };
        let snapshot = session.snapshot();
        *active = Some(session);
        Ok(snapshot)
    }

    pub(super) fn status(id: u64) -> Option<Transfer> {
        let mut active = lock(&ACTIVE);
        let session = active.as_mut()?;
        if lock(&session.progress).id != id { return None; }
        Some(session.snapshot())
    }

    pub(super) fn close(id: u64) -> bool {
        let mut active = lock(&ACTIVE);
        if active.as_ref().is_some_and(|s| lock(&s.progress).id == id) {
            active.take();
            true
        } else { false }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn only_phone_confirmation_finishes_the_transfer() {
            let mut t = Transfer {
                id: 1, title: "Test".into(), size: 100, sent: 0, phase: Phase::Waiting, qr_svg: Some("qr".into()),
            };
            t.event(Event::Connected);
            t.event(Event::Progress { file: "test.iemod".into(), sent: 40, size: 100 });
            assert_eq!((t.phase, t.sent), (Phase::Sending, 40));
            t.event(Event::Sent { file: "test.iemod".into() });
            assert_eq!(t.phase, Phase::Checking);
            t.event(Event::Installed { file: "test.iemod".into() });
            assert_eq!((t.phase, t.sent, t.qr_svg.as_ref()), (Phase::Installed, 100, None));
            t.expire();
            assert_eq!(t.phase, Phase::Installed);
        }

        #[test]
        fn expiry_hides_the_qr_and_cannot_become_connected() {
            let mut t = Transfer {
                id: 1, title: "Test".into(), size: 100, sent: 0, phase: Phase::Waiting, qr_svg: Some("qr".into()),
            };
            t.expire();
            t.event(Event::Connected);
            assert_eq!(t.phase, Phase::Expired);
            assert!(t.qr_svg.is_none());
        }
    }
}

#[tauri::command]
pub(crate) fn android_phone_start() -> Result<phone::Transfer, String> {
    OPS.check_idle("prepare.closeGame", "prepare.wait").map_err(fail)?;
    phone::start()
}

#[tauri::command]
pub(crate) fn android_phone_status(id: u64) -> Option<phone::Transfer> {
    phone::status(id)
}

#[tauri::command]
pub(crate) fn android_phone_close(id: u64) -> bool {
    phone::close(id)
}
