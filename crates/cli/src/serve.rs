//! `kaleidata serve`: an HTTP server for the embedded web app.

use std::error::Error;
use std::net::SocketAddr;
use std::sync::Arc;

use axum::Router;
use axum::http::header::IF_NONE_MATCH;
use axum::http::{HeaderMap, Method, Uri};
use tokio::net::TcpListener;

use crate::site::Site;

/// Serves until the process is told to stop. Requests are not logged: the
/// server should not collect who uses it.
pub fn run(address: SocketAddr) -> Result<(), Box<dyn Error>> {
    let site = Arc::new(Site::embedded()?);
    let app = Router::new().fallback(move |method: Method, uri: Uri, headers: HeaderMap| {
        let site = Arc::clone(&site);
        async move { site.respond(&method, uri.path(), headers.get(IF_NONE_MATCH)) }
    });
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(async {
            let listener = TcpListener::bind(address)
                .await
                .map_err(|error| format!("cannot listen on {address}: {error}"))?;
            println!("kaleidata is running at http://{}", listener.local_addr()?);
            println!("Press Ctrl+C to stop.");
            // Files only: nothing is lost by dropping the open connections.
            tokio::select! {
                result = async { axum::serve(listener, app).await } => result?,
                result = stopped() => result?,
            }
            Ok(())
        })
}

/// Waits for Ctrl+C or, as sent by `docker stop`, SIGTERM.
async fn stopped() -> std::io::Result<()> {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        let mut terminate = signal(SignalKind::terminate())?;
        tokio::select! {
            result = tokio::signal::ctrl_c() => result,
            _ = terminate.recv() => Ok(()),
        }
    }
    #[cfg(not(unix))]
    tokio::signal::ctrl_c().await
}
