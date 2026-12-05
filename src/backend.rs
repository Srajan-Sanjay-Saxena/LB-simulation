//! Backend pool and the strategy used to pick a backend per connection.
//!
//! Selection lives behind the [`Strategy`] trait so that later versions can
//! add weighted, least-connections, or hash-based strategies without touching
//! the proxy core. The basic version ships round-robin only.

use std::net::SocketAddr;
use std::sync::atomic::{AtomicUsize, Ordering};

/// A set of backends plus the strategy that chooses between them.
#[derive(Debug)]
pub struct Pool {
    backends: Vec<SocketAddr>,
    strategy: RoundRobin,
}

impl Pool {
    /// Build a pool from the configured backend addresses.
    pub fn new(backends: Vec<SocketAddr>) -> Self {
        Self {
            backends,
            strategy: RoundRobin::default(),
        }
    }

    /// Pick the backend to serve the next connection.
    ///
    /// Returns `None` only when the pool is empty, which config validation
    /// already rules out.
    pub fn next(&self) -> Option<SocketAddr> {
        self.strategy.pick(&self.backends)
    }

    /// Number of backends in the pool.
    pub fn len(&self) -> usize {
        self.backends.len()
    }
}

/// Selection strategy interface. Implementations decide which backend handles
/// the next connection given the current pool.
pub trait Strategy {
    fn pick(&self, backends: &[SocketAddr]) -> Option<SocketAddr>;
}

/// Hands out backends in order, wrapping around. The counter is atomic so it
/// is safe to share the pool across connection-handling tasks.
#[derive(Debug, Default)]
pub struct RoundRobin {
    counter: AtomicUsize,
}

impl Strategy for RoundRobin {
    fn pick(&self, backends: &[SocketAddr]) -> Option<SocketAddr> {
        if backends.is_empty() {
            return None;
        }
        let idx = self.counter.fetch_add(1, Ordering::Relaxed) % backends.len();
        Some(backends[idx])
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
        let picked: Vec<_> = (0..7).map(|_| pool.next().unwrap()).collect();
        assert_eq!(picked[0], picked[3]);
        assert_eq!(picked[0], picked[6]);
        assert_eq!(picked[1], picked[4]);
        assert_ne!(picked[0], picked[1]);
    }

    #[test]
    fn empty_pool_picks_nothing() {
        let pool = Pool::new(vec![]);
        assert!(pool.next().is_none());
    }
}
