//! Backends and the pool that hands them out.
//!
//! - [`Backend`]: one upstream server and its live connection count.
//! - [`Pool`]: all backends plus the selection strategy.
//! - [`lease`]: the RAII [`BackendLease`] that keeps connection counts correct.
//! - [`strategy`]: the [`Strategy`] trait and its implementations.

mod lease;
mod strategy;

use std::net::SocketAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

pub use lease::BackendLease;
use strategy::{RoundRobin, Strategy};

/// A single backend server and its live connection count.
///
/// The counter is private to the `backend` module. Only [`BackendLease`]
/// changes it, which keeps the count equal to the number of live leases.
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
    /// Returns a lease that counts the connection until it is dropped.
    /// Returns `None` only when the pool is empty, which config validation
    /// already rules out.
    pub fn acquire(&self) -> Option<BackendLease> {
        let index = self.strategy.pick(&self.backends)?;
        Some(BackendLease::new(Arc::clone(&self.backends[index])))
    }

    /// Number of backends in the pool.
    pub fn len(&self) -> usize {
        self.backends.len()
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
    fn acquire_follows_strategy_order() {
        let pool = Pool::new(addrs(3));
        let picked: Vec<_> = (0..4).map(|_| pool.acquire().unwrap().address()).collect();
        let expected = addrs(3);
        assert_eq!(picked, vec![expected[0], expected[1], expected[2], expected[0]]);
    }

    #[test]
    fn empty_pool_acquires_nothing() {
        let pool = Pool::new(vec![]);
        assert!(pool.acquire().is_none());
    }
}
