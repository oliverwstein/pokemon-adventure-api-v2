use lambda_runtime::{service_fn, Error, LambdaEvent};
use pokemon_adventure_api_v2::api::router::Router;
use serde_json::Value;
use tracing::info;

#[tokio::main]
async fn main() -> Result<(), Error> {
    // Initialize tracing
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .with_target(false)
        .without_time()
        .init();

    info!("Starting Pokemon Adventure API v2");

    // Initialize router
    let router = Router::new().await?;

    // Run the Lambda
    lambda_runtime::run(service_fn(move |event| {
        let router = router.clone();
        async move { router.call(event).await }
    }))
    .await
}