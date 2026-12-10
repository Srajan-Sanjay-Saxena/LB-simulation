//! RsLb: a load balancer in Rust.
//!
//! Basic version: a Layer 4 (TCP) round-robin reverse proxy. The listen
//! address and backends are hardcoded below for now.

mod backend;
mod balancer;
mod proxy;

use std::net::SocketAddr;
use std::sync::Arc;

use anyhow::Result;

use crate::backend::{Pool, RoundRobin};
use crate::balancer::{LoadBalancer, Mode, L4};

const LISTEN: &str = "127.0.0.1:8080";
const BACKENDS: [&str; 3] = ["127.0.0.1:9001", "127.0.0.1:9002", "127.0.0.1:9003"];

#[tokio::main]
async fn main() -> Result<()> {
    // Logging: controlled by RUST_LOG, defaults to info.
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info".into()),
        )
        .init();

    let listen: SocketAddr = LISTEN.parse()?;
    let backends = BACKENDS
        .iter()
        .map(|addr| addr.parse())
        .collect::<Result<Vec<SocketAddr>, _>>()?;

    let pool = Pool::new(backends, RoundRobin::default());
    let lb = Arc::new(LoadBalancer::new(Mode::Network(L4), pool));

    // Serve until Ctrl-C.
    tokio::select! {
        result = proxy::run(listen, lb) => result?,
        _ = tokio::signal::ctrl_c() => {
            tracing::info!("shutdown signal received, stopping");
        }
    }

    Ok(())
}
