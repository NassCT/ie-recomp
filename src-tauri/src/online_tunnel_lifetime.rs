//! One launch owns only a bounded set of loopback connections. Stopping it
//! shuts down both ends of all accepted sockets, even while their handlers
//! are blocked in HTTP reading, a TLS handshake or a plain stream copy.

use std::{
    collections::BTreeMap,
    io,
    net::{Shutdown, TcpStream},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
};

/// One WebSocket plus a few concurrent ticket/social requests is normal.
/// A local client must not hold an unlimited number of handler threads.
const MAX_ACTIVE: usize = 16;

struct Sockets {
    game: TcpStream,
    upstream: Option<TcpStream>,
}

#[derive(Default)]
struct Active {
    next: u64,
    sockets: BTreeMap<u64, Sockets>,
}

#[derive(Default)]
pub(super) struct TunnelLifetime {
    stopped: AtomicBool,
    active: Mutex<Active>,
}

impl TunnelLifetime {
    pub(super) fn running(&self) -> bool {
        !self.stopped.load(Ordering::Acquire)
    }

    /// Register before spawning a handler. The same lock makes admission
    /// atomic with stop; a stopped or saturated tunnel drops the new socket.
    pub(super) fn register(self: &Arc<Self>, game: &TcpStream) -> io::Result<Option<ConnectionLease>> {
        let mut active = self.active.lock().unwrap_or_else(|e| e.into_inner());
        if !self.running() || active.sockets.len() >= MAX_ACTIVE {
            return Ok(None);
        }
        let id = active.next;
        active.next = id.checked_add(1).ok_or_else(|| io::Error::other("too many tunnel connections"))?;
        active.sockets.insert(id, Sockets { game: game.try_clone()?, upstream: None });
        Ok(Some(ConnectionLease { lifetime: self.clone(), id }))
    }

    /// Return true only on the first stop. Socket shutdown is nonblocking:
    /// an already admitted account HTTP request can finish under its usual
    /// deadline, but its game socket is closed and no new work is admitted.
    pub(super) fn stop(&self) -> bool {
        let active = self.active.lock().unwrap_or_else(|e| e.into_inner());
        if self.stopped.swap(true, Ordering::AcqRel) {
            return false;
        }
        for sockets in active.sockets.values() {
            let _ = sockets.game.shutdown(Shutdown::Both);
            if let Some(server) = &sockets.upstream {
                let _ = server.shutdown(Shutdown::Both);
            }
        }
        true
    }

    #[cfg(test)]
    pub(super) fn active_count(&self) -> usize {
        self.active.lock().unwrap_or_else(|e| e.into_inner()).sockets.len()
    }
}

/// The registry entry lives exactly as long as its handler.
pub(super) struct ConnectionLease {
    lifetime: Arc<TunnelLifetime>,
    id: u64,
}

impl ConnectionLease {
    pub(super) fn active(&self) -> bool {
        self.lifetime.running()
    }

    pub(super) fn ensure_active(&self) -> io::Result<()> {
        if self.active() { Ok(()) } else { Err(io::Error::new(io::ErrorKind::ConnectionAborted, "online tunnel stopped")) }
    }

    /// Upstream connect may have completed while stop was happening. Either
    /// register its socket under the stop lock, or close it immediately.
    pub(super) fn attach_upstream(&self, server: &TcpStream) -> io::Result<()> {
        let mut active = self.lifetime.active.lock().unwrap_or_else(|e| e.into_inner());
        if !self.active() {
            let _ = server.shutdown(Shutdown::Both);
            return self.ensure_active();
        }
        let sockets = active.sockets.get_mut(&self.id)
            .ok_or_else(|| io::Error::other("missing tunnel connection"))?;
        sockets.upstream = Some(server.try_clone()?);
        Ok(())
    }
}

impl Drop for ConnectionLease {
    fn drop(&mut self) {
        self.lifetime.active.lock().unwrap_or_else(|e| e.into_inner()).sockets.remove(&self.id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{io::Read, net::TcpListener, time::Duration};

    fn pair() -> (TcpStream, TcpStream) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let client = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let (server, _) = listener.accept().unwrap();
        client.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
        (client, server)
    }

    fn assert_closed(mut peer: TcpStream) {
        match peer.read(&mut [0u8; 1]) {
            Ok(0) => {}
            Err(e) if matches!(e.kind(), io::ErrorKind::ConnectionReset | io::ErrorKind::ConnectionAborted | io::ErrorKind::NotConnected) => {}
            other => panic!("stopped socket remained open: {other:?}"),
        }
    }

    #[test]
    fn stop_closes_both_accepted_sockets_and_refuses_late_upstream() {
        let lifetime = Arc::new(TunnelLifetime::default());
        let (game_peer, game) = pair();
        let (upstream_peer, upstream) = pair();
        let lease = lifetime.register(&game).unwrap().unwrap();
        lease.attach_upstream(&upstream).unwrap();
        assert_eq!(lifetime.active_count(), 1);
        assert!(lifetime.stop());
        assert!(!lifetime.stop());
        assert!(!lease.active());
        assert_closed(game_peer);
        assert_closed(upstream_peer);
        let (late_peer, late) = pair();
        assert!(lease.attach_upstream(&late).is_err());
        assert_closed(late_peer);
        assert!(lifetime.register(&game).unwrap().is_none());
        drop(lease);
        assert_eq!(lifetime.active_count(), 0);
    }

    #[test]
    fn saturation_is_bounded_and_a_finished_handler_frees_its_slot() {
        let lifetime = Arc::new(TunnelLifetime::default());
        let mut held = Vec::new();
        for _ in 0..MAX_ACTIVE {
            let (peer, game) = pair();
            let lease = lifetime.register(&game).unwrap().unwrap();
            held.push((peer, game, lease));
        }
        let (_peer, next) = pair();
        assert!(lifetime.register(&next).unwrap().is_none());
        drop(held.pop());
        assert!(lifetime.register(&next).unwrap().is_some());
        // The temporary lease was released immediately, not left registered.
        assert_eq!(lifetime.active_count(), MAX_ACTIVE - 1);
        drop(held);
        assert_eq!(lifetime.active_count(), 0);
    }
}
