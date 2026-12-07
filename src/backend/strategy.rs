//! Backend selection strategies.
//!
//! A [`Strategy`] decides which backend handles the next connection. New
//! algorithms (least-connections, weighted, hash-based) are added here by
//! implementing the trait, without touching the pool or the proxy.

use std::sync::atomic::{AtomicUsize, Ordering};

use super::Backend;

/// Selection strategy interface. Implementations return the index into
/// `backends` of the backend to use, or `None` if there are no backends.
///
/// `Send + Sync` is required because one strategy is shared by every
/// connection task through `Arc<Pool<S>>`.
pub trait Strategy: Send + Sync {
    fn pick(&self, backends: &[Backend]) -> Option<usize>;
}

/// Hands out backends in order, wrapping around. The counter is atomic so it
/// is safe to share across connection-handling tasks.
#[derive(Debug, Default)]
pub struct RoundRobin {
    counter: AtomicUsize,
}

impl Strategy for RoundRobin {
    fn pick(&self, backends: &[Backend]) -> Option<usize> {
        if backends.is_empty() {
            return None;
        }
        Some(self.counter.fetch_add(1, Ordering::Relaxed) % backends.len())
    }
}

/// Picks the backend with the fewest active connections. On a tie, the
/// backend that comes first in the list wins.
#[derive(Debug, Default)]
pub struct LeastConnection;

impl Strategy for LeastConnection {
    fn pick(&self, backends: &[Backend]) -> Option<usize> {
        backends
            .iter()
            .enumerate()
            .min_by_key(|(_, backend)| backend.active_connections.load(Ordering::Relaxed))
            .map(|(index, _)| index)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn backends(n: usize) -> Vec<Backend> {
        (0..n)
            .map(|i| Backend::new(format!("127.0.0.1:{}", 9000 + i).parse().unwrap()))
            .collect()
    }

    /// Give each backend the connection count at the same position in `counts`.
    fn backends_with_counts(counts: &[usize]) -> Vec<Backend> {
        let pool = backends(counts.len());
        for (backend, &count) in pool.iter().zip(counts) {
            backend.active_connections.store(count, Ordering::Relaxed);
        }
        pool
    }

    #[test]
    fn round_robin_cycles_in_order_and_wraps() {
        let rr = RoundRobin::default();
        let pool = backends(3);
        let picked: Vec<_> = (0..7).map(|_| rr.pick(&pool).unwrap()).collect();
        assert_eq!(picked, vec![0, 1, 2, 0, 1, 2, 0]);
    }

    #[test]
    fn round_robin_on_empty_picks_nothing() {
        let rr = RoundRobin::default();
        assert!(rr.pick(&[]).is_none());
    }

    #[test]
    fn least_connection_picks_the_least_loaded_backend() {
        let pool = backends_with_counts(&[5, 2, 7]);
        assert_eq!(LeastConnection.pick(&pool), Some(1));
    }

    #[test]
    fn least_connection_breaks_ties_with_the_first_backend() {
        let pool = backends_with_counts(&[3, 1, 1]);
        assert_eq!(LeastConnection.pick(&pool), Some(1));
    }

    #[test]
    fn least_connection_with_all_idle_picks_the_first_backend() {
        let pool = backends(3);
        assert_eq!(LeastConnection.pick(&pool), Some(0));
    }

    #[test]
    fn least_connection_follows_changing_counts() {
        let pool = backends_with_counts(&[0, 1]);
        assert_eq!(LeastConnection.pick(&pool), Some(0));

        // Backend 0 gets two new connections and is now the busiest.
        pool[0].active_connections.fetch_add(2, Ordering::Relaxed);
        assert_eq!(LeastConnection.pick(&pool), Some(1));

        // Backend 0's connections close, so it is the least loaded again.
        pool[0].active_connections.fetch_sub(2, Ordering::Relaxed);
        assert_eq!(LeastConnection.pick(&pool), Some(0));
    }

    #[test]
    fn least_connection_on_empty_picks_nothing() {
        assert!(LeastConnection.pick(&[]).is_none());
    }
}
