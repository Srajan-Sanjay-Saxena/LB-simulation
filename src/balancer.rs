//! Load balancer modes.
//!
//! - [`Mode`]: which mode this load balancer runs in, chosen at runtime.
//! - [`Balancing`]: what every mode must implement.
//! - [`LoadBalancer`]: the mode plus the backend pool it uses.

use anyhow::{Context, Result};
use tokio::io;
use tokio::net::TcpStream;

use crate::backend::{Pool, Strategy};

/// The mode a load balancer runs in.
#[derive(Debug)]
pub enum Mode {
    /// Layer 4: network/transport level, raw TCP.
    Network(L4),
    /// Layer 7: application level, HTTP.
    Application(L7),
}

/// Behaviour every mode implements: handle one client connection.
pub trait Balancing {
    async fn handle_connection<S: Strategy>(
        &self,
        client: TcpStream,
        pool: &Pool<S>,
    ) -> Result<()>;
}

/// Layer 4 mode: forwards raw TCP bytes without reading the protocol.
#[derive(Debug)]
pub struct L4;

impl Balancing for L4 {
    async fn handle_connection<S: Strategy>(
        &self,
        mut client: TcpStream,
        pool: &Pool<S>,
    ) -> Result<()> {
        let backend_addr = pool.next().context("no backend available")?;
        let mut backend = TcpStream::connect(backend_addr)
            .await
            .with_context(|| format!("connecting to backend {backend_addr}"))?;

        io::copy_bidirectional(&mut client, &mut backend)
            .await
            .context("proxying data")?;
        Ok(())
    }
}

/// Layer 7 mode: will parse HTTP requests. Not implemented yet.
#[derive(Debug)]
pub struct L7;

impl Balancing for L7 {
    async fn handle_connection<S: Strategy>(
        &self,
        _client: TcpStream,
        _pool: &Pool<S>,
    ) -> Result<()> {
        anyhow::bail!("L7 mode is not implemented yet")
    }
}

/// A mode plus the pool of backends it balances across.
#[derive(Debug)]
pub struct LoadBalancer<S> {
    mode: Mode,
    pool: Pool<S>,
}

impl<S: Strategy> LoadBalancer<S> {
    pub fn new(mode: Mode, pool: Pool<S>) -> Self {
        Self { mode, pool }
    }

    /// Hand one client connection to the current mode.
    pub async fn handle(&self, client: TcpStream) -> Result<()> {
        match &self.mode {
            Mode::Network(l4) => l4.handle_connection(client, &self.pool).await,
            Mode::Application(l7) => l7.handle_connection(client, &self.pool).await,
        }
    }

    /// Number of backends in the pool.
    pub fn backend_count(&self) -> usize {
        self.pool.len()
    }
}
