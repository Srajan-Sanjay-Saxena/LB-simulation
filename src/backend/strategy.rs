//! Backend selection strategies.
//!
//! A [`Strategy`] decides which backend handles the next connection. New
//! algorithms (least-connections, weighted, hash-based) are added here by
//! implementing the trait, without touching the pool, the lease, or the proxy.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use super::Backend;

/// Selection strategy interface. Implementations return the index into
/// `backends` of the backend to use, or `None` if there are no backends.
pub trait Strategy {
    fn pick(&self, backends: &[Arc<Backend>]) -> Option<usize>;
}

/// Hands out backends in order, wrapping around. The counter is atomic so it
/// is safe to share across connection-handling tasks.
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

    fn backends(n: usize) -> Vec<Arc<Backend>> {
        (0..n)
            .map(|i| {
                let addr = format!("127.0.0.1:{}", 9000 + i).parse().unwrap();
                Arc::new(Backend::new(addr))
            })
            .collect()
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
}
