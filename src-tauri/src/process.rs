//! What keeps the launcher busy: the game it started, and a long job (the preparation). Each is
//! asked from the thing itself (the game's process, a guard held while the job runs), so a
//! "busy" state can never outlive the game or the job: a panic, or a game closed while its
//! waiting thread was late, cannot leave the launcher saying « close the game » for nothing.

use std::process::Child;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;

/// Given to the game: when set, "Restart" in its pause menu exits with this code instead of
/// starting a new process itself, and the launcher starts it again ([`Game::follow`]). A process
/// started by the game itself was a stranger to the launcher: the launcher thought the game had
/// quit (its music came back) and the new process wrote no log.
pub const RESTART_ENV: &str = "NTR_RESTART_EXIT_CODE";
pub const RESTART_CODE: i32 = 75;

/// The game started by the launcher.
pub struct Game {
    /// Between the check and the start (the safety copy, the log): a second start is refused.
    starting: AtomicBool,
    child: Mutex<Option<Child>>,
}

/// Held while the game starts; dropped (even by a panic), the start is over.
pub struct Starting<'a>(&'a AtomicBool);

impl Drop for Starting<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::SeqCst);
    }
}

impl Game {
    pub const fn new() -> Game {
        Game { starting: AtomicBool::new(false), child: Mutex::new(None) }
    }

    fn slot(&self) -> std::sync::MutexGuard<'_, Option<Child>> {
        self.child.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The game's process is alive (or being started). A process that ended is forgotten here,
    /// whether or not the waiting thread has seen it yet.
    pub fn running(&self) -> bool {
        if self.starting.load(Ordering::SeqCst) {
            return true;
        }
        let mut slot = self.slot();
        match slot.as_mut().map(|c| c.try_wait()) {
            Some(Ok(None)) => true,
            Some(_) => {
                *slot = None;
                false
            }
            None => false,
        }
    }

    /// Reserves the start: `None` while a game runs or starts.
    pub fn reserve(&self) -> Option<Starting<'_>> {
        if self.running() || self.starting.swap(true, Ordering::SeqCst) {
            return None;
        }
        Some(Starting(&self.starting))
    }

    /// The game started: it is followed from now on (the reservation ends).
    pub fn started(&self, reserved: Starting<'_>, child: Child) {
        *self.slot() = Some(child);
        drop(reserved);
    }

    /// Follows the game until it really ends: when it exits with [`RESTART_CODE`] ("Restart"
    /// in its pause menu, see [`RESTART_ENV`]), it is started again with `spawn` and the same
    /// session goes on (music off, same log). Returns the final exit code.
    pub fn follow(&self, mut spawn: impl FnMut() -> std::io::Result<Child>) -> Option<i32> {
        loop {
            let code = self.wait();
            if code != Some(RESTART_CODE) {
                return code;
            }
            // Another start cannot slip in between: it is reserved until the new process runs.
            let Some(reserved) = self.reserve() else { return code };
            match spawn() {
                Ok(child) => self.started(reserved, child),
                Err(e) => {
                    eprintln!("[game] restart failed: {e}");
                    return code;
                }
            }
        }
    }

    /// Waits until the game ends; its exit code (none if it was killed or already forgotten).
    pub fn wait(&self) -> Option<i32> {
        loop {
            {
                let mut slot = self.slot();
                match slot.as_mut().map(|c| c.try_wait()) {
                    None => return None,
                    Some(Ok(Some(status))) => {
                        *slot = None;
                        return status.code();
                    }
                    Some(Err(_)) => {
                        *slot = None;
                        return None;
                    }
                    Some(Ok(None)) => {}
                }
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }
}

impl Default for Game {
    fn default() -> Self {
        Game::new()
    }
}

/// A long job that runs once at a time (the preparation), and the request to stop it.
pub struct Job {
    busy: AtomicBool,
    pub cancel: AtomicBool,
}

/// Held while the job runs; dropped (at its end, or by a panic), the job is over.
pub struct Running<'a>(&'a Job);

impl Drop for Running<'_> {
    fn drop(&mut self) {
        self.0.busy.store(false, Ordering::SeqCst);
        self.0.cancel.store(false, Ordering::SeqCst);
    }
}

impl Job {
    pub const fn new() -> Job {
        Job { busy: AtomicBool::new(false), cancel: AtomicBool::new(false) }
    }

    pub fn busy(&self) -> bool {
        self.busy.load(Ordering::SeqCst)
    }

    /// Starts the job: `None` if it is already running.
    pub fn start(&self) -> Option<Running<'_>> {
        if self.busy.swap(true, Ordering::SeqCst) {
            return None;
        }
        self.cancel.store(false, Ordering::SeqCst);
        Some(Running(self))
    }

    /// Asks the job to stop; false when none runs (nothing to cancel).
    pub fn request_cancel(&self) -> bool {
        if !self.busy() {
            return false;
        }
        self.cancel.store(true, Ordering::SeqCst);
        true
    }

    pub fn cancelling(&self) -> bool {
        self.busy() && self.cancel.load(Ordering::SeqCst)
    }
}

impl Default for Job {
    fn default() -> Self {
        Job::new()
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn sleeper(seconds: &str) -> Child {
        std::process::Command::new("sleep").arg(seconds).spawn().unwrap()
    }

    #[test]
    fn game_running_follows_the_process() {
        let game = Game::new();
        assert!(!game.running());
        let r = game.reserve().unwrap();
        // While it starts, a second start is refused, and the game counts as running.
        assert!(game.running());
        assert!(game.reserve().is_none());
        game.started(r, sleeper("0.3"));
        assert!(game.running());
        assert!(game.reserve().is_none());
        // Ended: no longer running, even if nobody waited for it.
        std::thread::sleep(Duration::from_millis(700));
        assert!(!game.running());
        assert!(game.reserve().is_some());
    }

    #[test]
    fn game_wait_returns_the_exit_code() {
        let game = Game::new();
        let r = game.reserve().unwrap();
        game.started(r, std::process::Command::new("sh").args(["-c", "exit 3"]).spawn().unwrap());
        assert_eq!(game.wait(), Some(3));
        assert!(!game.running());
    }

    #[test]
    fn follow_starts_the_game_again_on_restart() {
        let game = Game::new();
        let r = game.reserve().unwrap();
        let restart = format!("exit {RESTART_CODE}");
        game.started(r, std::process::Command::new("sh").args(["-c", &restart]).spawn().unwrap());
        let mut starts = 0;
        let code = game.follow(|| {
            starts += 1;
            let script = if starts < 2 { restart.clone() } else { "exit 4".into() };
            std::process::Command::new("sh").args(["-c", &script]).spawn()
        });
        assert_eq!(starts, 2, "started again after each restart");
        assert_eq!(code, Some(4), "the real end is reported once");
        assert!(!game.running());
        // A restart that cannot start reports the end.
        let r = game.reserve().unwrap();
        game.started(r, std::process::Command::new("sh").args(["-c", &restart]).spawn().unwrap());
        assert_eq!(game.follow(|| Err(std::io::Error::other("gone"))), Some(RESTART_CODE));
        assert!(!game.running());
    }

    #[test]
    fn failed_start_frees_the_game() {
        let game = Game::new();
        {
            let _r = game.reserve().unwrap();
            // The start fails here (the guard is dropped without a process).
        }
        assert!(!game.running());
        // Even a panic while starting frees it.
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _r = game.reserve().unwrap();
            panic!("start failed");
        }));
        assert!(result.is_err());
        assert!(!game.running());
    }

    #[test]
    fn job_once_at_a_time_and_cancel_resets() {
        let job = Job::new();
        assert!(!job.request_cancel(), "nothing to cancel");
        let running = job.start().unwrap();
        assert!(job.busy());
        assert!(job.start().is_none());
        assert!(job.request_cancel());
        assert!(job.cancelling());
        drop(running);
        assert!(!job.busy());
        assert!(!job.cancelling());
        // A new job does not inherit the old cancel request.
        let _again = job.start().unwrap();
        assert!(!job.cancel.load(Ordering::SeqCst));
    }
}
