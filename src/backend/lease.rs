//! RAII lease for one connection slot on a backend.
//!
//! Creating a [`BackendLease`] increments the backend's connection count, and
//! dropping it decrements the count. Both halves live in this file, so the
//! pairing is easy to audit. Because `Drop` runs on every exit path (normal
//! completion, an early `?` return, a panic that unwinds, or task
//! cancellation), a slot can never leak.
//!
//! The lease cannot be built outside the `backend` module, cloned, or
//! released manually. That keeps one invariant: a backend's count equals the
//! number of live leases on it.

use std::net::SocketAddr;
use std::sync::atomic::Ordering;
use std::sync::Arc;

use super::Backend;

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
    /// Reserve a slot on `backend`. Only the `backend` module may create
    /// leases, so every lease is guaranteed to have done the matching `+1`.
    pub(super) fn new(backend: Arc<Backend>) -> Self {
        backend.active_connections.fetch_add(1, Ordering::Relaxed);
        Self { backend }
    }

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::Pool;

    fn single_backend_pool() -> (Pool, Arc<Backend>) {
        // One backend so every acquire lands on it, making the count easy to read.
        let pool = Pool::new(vec!["127.0.0.1:9000".parse().unwrap()]);
        let backend = Arc::clone(&pool.backends[0]);
        (pool, backend)
    }

    #[test]
    fn lease_tracks_active_connections() {
        let (pool, backend) = single_backend_pool();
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
        let (pool, backend) = single_backend_pool();

        // A scope that acquires then bails out early, as a failed connect would.
        #[allow(clippy::needless_return)]
        fn handle(pool: &Pool) {
            let _lease = pool.acquire().unwrap();
            return; // lease dropped here despite the early return
        }

        handle(&pool);
        assert_eq!(backend.active_connections(), 0);
    }
}
