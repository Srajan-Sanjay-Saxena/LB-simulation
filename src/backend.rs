//! Backends and the pool that hands them out.
//!
//! - [`Backend`]: one upstream server.
//! - [`Pool`]: all backends plus the selection strategy.
//! - [`strategy`]: the [`Strategy`] trait and its implementations.

mod strategy;

use std::{net::SocketAddr, sync::atomic::AtomicUsize};

pub use strategy::{LeastConnection, RoundRobin, Strategy};

/// A single backend server.
#[derive(Debug)]
pub struct Backend {
    address: SocketAddr,
    active_connections: AtomicUsize,
}

impl Backend {
    fn new(address: SocketAddr) -> Self {
        Self {
            address: address,
            active_connections: AtomicUsize::new(0),
        }
    }
}

/// A set of backends plus the strategy `S` that chooses between them.
///
/// The strategy is a type parameter, so each pool is compiled for one
/// strategy and `pick` is a direct call, not a dynamic dispatch.
#[derive(Debug)]
pub struct Pool<S> {
    backends: Vec<Backend>,
    strategy: S,
}

impl<S: Strategy> Pool<S> {
    /// Build a pool from the backend addresses and the strategy to use.
    pub fn new(addresses: Vec<SocketAddr>, strategy: S) -> Self {
        Self {
            backends: addresses.into_iter().map(Backend::new).collect(),
            strategy,
        }
    }

    /// Pick the backend address for the next connection.
    ///
    /// Returns `None` only when the pool is empty.
    pub fn next(&self) -> Option<SocketAddr> {
        let index = self.strategy.pick(&self.backends)?;
        Some(self.backends[index].address)
    }

    /// Number of backends in the pool.
    pub fn len(&self) -> usize {
        self.backends.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::Ordering;

    fn addrs(n: usize) -> Vec<SocketAddr> {
        (0..n)
            .map(|i| format!("127.0.0.1:{}", 9000 + i).parse().unwrap())
            .collect()
    }

    #[test]
    fn next_follows_strategy_order() {
        let pool = Pool::new(addrs(3), RoundRobin::default());
        let picked: Vec<_> = (0..4).map(|_| pool.next().unwrap()).collect();
        let expected = addrs(3);
        assert_eq!(
            picked,
            vec![expected[0], expected[1], expected[2], expected[0]]
        );
    }

    #[test]
    fn empty_pool_picks_nothing() {
        let pool = Pool::new(vec![], RoundRobin::default());
        assert!(pool.next().is_none());
    }

    #[test]
    fn pool_with_least_connection_returns_least_loaded_address() {
        let pool = Pool::new(addrs(3), LeastConnection);
        pool.backends[0].active_connections.store(4, Ordering::Relaxed);
        pool.backends[1].active_connections.store(1, Ordering::Relaxed);
        pool.backends[2].active_connections.store(3, Ordering::Relaxed);

        assert_eq!(pool.next(), Some(addrs(3)[1]));
    }
}
