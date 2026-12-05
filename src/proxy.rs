//! The TCP reverse proxy.
//!
//! RsLb listens on one address, and for every incoming connection it picks a
//! backend from the [`Pool`] and splices bytes between client and backend in
//! both directions until either side closes. This is a Layer 4 proxy: it does
//! not inspect or parse the application protocol, which keeps the basic
//! version simple and protocol-agnostic.

use std::sync::Arc;

use anyhow::{Context, Result};
use tokio::io;
use tokio::net::{TcpListener, TcpStream};

use crate::backend::Pool;

/// Bind the listen socket and serve connections until the process is stopped.
pub async fn run(listen: std::net::SocketAddr, pool: Arc<Pool>) -> Result<()> {
    let listener = TcpListener::bind(listen)
        .await
        .with_context(|| format!("binding listen address {listen}"))?;
    tracing::info!(%listen, backends = pool.len(), "RsLb listening");

    loop {
        let (client, peer) = match listener.accept().await {
            Ok(conn) => conn,
            Err(err) => {
                // A single accept failure (e.g. fd limit) should not kill the
                // whole load balancer; log and keep serving.
                tracing::warn!(error = %err, "accept failed");
                continue;
            }
        };

        let pool = Arc::clone(&pool);
        tokio::spawn(async move {
            if let Err(err) = handle_connection(client, peer, pool).await {
                tracing::warn!(%peer, error = %err, "connection error");
            }
        });
    }
}

/// Forward a single client connection to a chosen backend.
async fn handle_connection(
    mut client: TcpStream,
    peer: std::net::SocketAddr,
    pool: Arc<Pool>,
) -> Result<()> {
    // The lease reserves a connection slot on the chosen backend. It lives
    // until the end of this function, so the backend's connection count is
    // released automatically on every exit path, including the `?` early
    // returns below and task cancellation.
    let lease = pool.acquire().context("no backend available")?;
    let backend_addr = lease.address();
    tracing::debug!(%peer, %backend_addr, active = lease.active_connections(), "routing connection");

    let mut backend = TcpStream::connect(backend_addr)
        .await
        .with_context(|| format!("connecting to backend {backend_addr}"))?;

    // Splice both directions concurrently until EOF on either side.
    let (from_client, from_backend) =
        io::copy_bidirectional(&mut client, &mut backend)
            .await
            .context("proxying data")?;

    tracing::debug!(
        %peer,
        %backend_addr,
        bytes_to_backend = from_client,
        bytes_to_client = from_backend,
        "connection closed"
    );
    Ok(())
}
