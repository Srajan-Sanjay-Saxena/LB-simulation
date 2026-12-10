//! Accept loop: listens on one address and hands every client connection to
//! the [`LoadBalancer`].

use std::net::SocketAddr;
use std::sync::Arc;

use anyhow::{Context, Result};
use tokio::net::TcpListener;

use crate::backend::Strategy;
use crate::balancer::LoadBalancer;

/// Bind the listen socket and serve connections until the process is stopped.
pub async fn run<S: Strategy + 'static>(
    listen: SocketAddr,
    lb: Arc<LoadBalancer<S>>,
) -> Result<()> {
    let listener = TcpListener::bind(listen)
        .await
        .with_context(|| format!("binding listen address {listen}"))?;
    tracing::info!(%listen, backends = lb.backend_count(), "RsLb listening");

    loop {
        let (client, peer) = match listener.accept().await {
            Ok(conn) => conn,
            Err(err) => {
                tracing::warn!(error = %err, "accept failed");
                continue;
            }
        };

        let lb = Arc::clone(&lb);
        tokio::spawn(async move {
            if let Err(err) = lb.handle(client).await {
                tracing::warn!(%peer, error = %err, "connection error");
            }
        });
    }
}
