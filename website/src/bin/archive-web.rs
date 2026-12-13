use anyhow::{Context, Result, ensure};
use ausfigures::{release::dist, server::router};
use std::env;
#[tokio::main(worker_threads = 2)]
async fn main() -> Result<()> {
    let args: Vec<_> = env::args().skip(1).collect();
    ensure!(
        args.is_empty() || args == ["--baseline"],
        "usage: archive-web [--baseline]"
    );
    let name = if args.is_empty() {
        "current"
    } else {
        "baseline"
    };
    let dir = dist().join(name);
    let site = router(&dir).context("Run archive-build for this snapshot first")?;
    let host = env::var("AUSFIGURES_HOST").unwrap_or_else(|_| "127.0.0.1".to_string());
    let port = env::var("PORT")
        .unwrap_or_else(|_| "3187".to_string())
        .parse::<u16>()?;
    let listener = tokio::net::TcpListener::bind((host.as_str(), port)).await?;
    eprintln!(
        "AusFigures {name} listening on http://{}",
        listener.local_addr()?
    );
    axum::serve(listener, site)
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}
