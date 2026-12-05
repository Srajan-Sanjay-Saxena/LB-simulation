//! RsLb: a load balancer in Rust.
//!
//! Basic version: a Layer 4 (TCP) round-robin reverse proxy. Reads a TOML
//! config for the listen address and backend list, then forwards every
//! connection to a backend chosen in round-robin order.
//!
//! Usage:
//!     rslb [path/to/config.toml]
//!
//! The config path defaults to `config.toml` in the working directory.

mod backend;
mod config;
mod proxy;

use std::sync::Arc;

use anyhow::Result;

use crate::backend::Pool;
use crate::config::Config;

#[tokio::main]
async fn main() -> Result<()> {
    // Logging: controlled by RUST_LOG, defaults to info.
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info".into()),
        )
        .init();

    let config_path = std::env::args().nth(1).unwrap_or_else(|| "config.toml".into());
    let config = Config::load(&config_path)?;
    tracing::info!(path = %config_path, "config loaded");

    let pool = Arc::new(Pool::new(config.backends));

    // Serve until Ctrl-C.
    tokio::select! {
        result = proxy::run(config.listen, pool) => result?,
        _ = tokio::signal::ctrl_c() => {
            tracing::info!("shutdown signal received, stopping");
        }
    }

    Ok(())
}
