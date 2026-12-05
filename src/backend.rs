//! Backend pool, per-backend connection tracking, and the strategy used to
//! pick a backend per connection.
//!
//! Each [`Backend`] carries a live count of the connections RsLb currently has
//! open to it. Selection hands back a [`BackendLease`] rather than a bare
//! address: the lease increments the chosen backend's counter when created and
//! decrements it when dropped. Because `Drop` runs on any exit path, including
//! an early `return` or a cancelled task, the counter can never leak a
//! connection that no longer exists.
//!
//! Selection itself lives behind the [`Strategy`] trait so later versions can
//! add weighted, least-connections, or hash-based strategies without touching
//! the proxy core. The basic version ships round-robin only; the connection
//! counts it now maintains are what a least-connections strategy will read.

use std::net::SocketAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

/// A single backend server and its live connection count.
#[derive(Debug)]
pub struct Backend {
    address: SocketAddr,
    active_connections: AtomicUsize,
}

impl Backend {
    fn new(address: SocketAddr) -> Self {
        Self {
            address,
            active_connections: AtomicUsize::new(0),
        }
    }

    /// Address RsLb forwards to for this backend.
    pub fn address(&self) -> SocketAddr {
        self.address
    }

    /// Connections RsLb currently has open to this backend.
    pub fn active_connections(&self) -> usize {
        self.active_connections.load(Ordering::Relaxed)
    }
}

/// A set of backends plus the strategy that chooses between them.
#[derive(Debug)]
pub struct Pool {
    backends: Vec<Arc<Backend>>,
    strategy: RoundRobin,
}

impl Pool {
    /// Build a pool from the configured backend addresses.
    pub fn new(addresses: Vec<SocketAddr>) -> Self {
        let backends = addresses
            .into_iter()
            .map(|addr| Arc::new(Backend::new(addr)))
            .collect();
        Self {
            backends,
            strategy: RoundRobin::default(),
        }
    }

    /// Reserve a backend for the next connection.
    ///
    /// Increments the chosen backend's connection count and returns a lease
    /// that releases it on drop. Returns `None` only when the pool is empty,
    /// which config validation already rules out.
    pub fn acquire(&self) -> Option<BackendLease> {
        let index = self.strategy.pick(&self.backends)?;
        let backend = Arc::clone(&self.backends[index]);
        backend.active_connections.fetch_add(1, Ordering::Relaxed);
        Some(BackendLease { backend })
    }

    /// Number of backends in the pool.
    pub fn len(&self) -> usize {
        self.backends.len()
    }
}

/// A reserved connection slot on one backend.
///
/// Hold the lease for as long as the connection is being handled. When it goes
/// out of scope, [`Drop`] decrements the backend's connection count. There is
/// no manual `release` call to forget on an error path.
#[derive(Debug)]
pub struct BackendLease {
    backend: Arc<Backend>,
}

impl BackendLease {
    /// Address of the leased backend, used to open the upstream connection.
    pub fn address(&self) -> SocketAddr {
        self.backend.address()
    }

    /// Connections currently open to the leased backend, including this one.
    pub fn active_connections(&self) -> usize {
        self.backend.active_connections()
    }
}

impl Drop for BackendLease {
    fn drop(&mut self) {
        // Relaxed is sufficient: we only need the decrement itself to be
        // atomic (no lost updates across tasks). We are not using this counter
        // to publish or synchronize any other memory, so no Acquire/Release
        // ordering is required.
        self.backend
            .active_connections
            .fetch_sub(1, Ordering::Relaxed);
    }
}

/// Selection strategy interface. Implementations decide which backend handles
/// the next connection, returning its index into `backends`.
pub trait Strategy {
    fn pick(&self, backends: &[Arc<Backend>]) -> Option<usize>;
}

/// Hands out backends in order, wrapping around. The counter is atomic so it
/// is safe to share the pool across connection-handling tasks.
#[derive(Debug, Default)]
pub struct RoundRobin {
    counter: AtomicUsize,
}

impl Strategy for RoundRobin {
    fn pick(&self, backends: &[Arc<Backend>]) -> Option<usize> {
        if backends.is_empty() {
            return None;
        }
        Some(self.counter.fetch_add(1, Ordering::Relaxed) % backends.len())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn addrs(n: usize) -> Vec<SocketAddr> {
        (0..n)
            .map(|i| format!("127.0.0.1:{}", 9000 + i).parse().unwrap())
            .collect()
    }

    #[test]
    fn round_robin_cycles_in_order_and_wraps() {
        let pool = Pool::new(addrs(3));
        let picked: Vec<_> = (0..7).map(|_| pool.acquire().unwrap().address()).collect();
        assert_eq!(picked[0], picked[3]);
        assert_eq!(picked[0], picked[6]);
        assert_eq!(picked[1], picked[4]);
        assert_ne!(picked[0], picked[1]);
    }

    #[test]
    fn empty_pool_acquires_nothing() {
        let pool = Pool::new(vec![]);
        assert!(pool.acquire().is_none());
    }

    #[test]
    fn lease_tracks_active_connections() {
        // One backend so every acquire lands on it, making the count easy to read.
        let pool = Pool::new(addrs(1));
        let backend = Arc::clone(&pool.backends[0]);
        assert_eq!(backend.active_connections(), 0);

        let lease_a = pool.acquire().unwrap();
        let lease_b = pool.acquire().unwrap();
        assert_eq!(backend.active_connections(), 2);

        drop(lease_a);
        assert_eq!(backend.active_connections(), 1);

        drop(lease_b);
        assert_eq!(backend.active_connections(), 0);
    }

    #[test]
    fn early_return_still_releases_the_lease() {
        let pool = Pool::new(addrs(1));
        let backend = Arc::clone(&pool.backends[0]);

        // A scope that acquires then bails out early, as a failed connect would.
        fn handle(pool: &Pool) {
            let _lease = pool.acquire().unwrap();
            return; // lease dropped here despite the early return
        }

        handle(&pool);
        assert_eq!(backend.active_connections(), 0);
    }
}
