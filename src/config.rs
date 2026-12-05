//! Configuration loading for RsLb.
//!
//! The config is read from a TOML file. For the basic version it only needs
//! the address RsLb listens on and the list of backend addresses to balance
//! across.

use std::net::SocketAddr;
use std::path::Path;

use anyhow::{Context, Result};
use serde::Deserialize;

/// Top-level configuration, deserialized from the TOML file.
#[derive(Debug, Clone, Deserialize)]
pub struct Config {
    /// Address RsLb accepts client connections on, e.g. "127.0.0.1:8080".
    pub listen: SocketAddr,

    /// Backend servers traffic is forwarded to. Must contain at least one.
    #[serde(default)]
    pub backends: Vec<SocketAddr>,
}

impl Config {
    /// Load and validate the config from a TOML file at `path`.
    pub fn load(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let raw = std::fs::read_to_string(path)
            .with_context(|| format!("reading config file {}", path.display()))?;
        let config: Config = toml::from_str(&raw)
            .with_context(|| format!("parsing config file {}", path.display()))?;
        config.validate()?;
        Ok(config)
    }

    /// Reject configs that cannot produce a working load balancer.
    fn validate(&self) -> Result<()> {
        anyhow::ensure!(
            !self.backends.is_empty(),
            "config must list at least one backend under `backends`"
        );
        Ok(())
    }
}
