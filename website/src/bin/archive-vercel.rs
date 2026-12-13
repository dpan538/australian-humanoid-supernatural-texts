//! The function and the local process share the entire HTTP router.
use std::path::Path;
use tower::Layer;
use vercel_runtime::{Error, axum::VercelLayer, run};

#[tokio::main(worker_threads = 2)]
async fn main() -> Result<(), Error> {
    let app = ausfigures::server::router(Path::new("bundle"))?;
    run(VercelLayer::new().layer(app)).await
}
