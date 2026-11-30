//! Binary entrypoint for `dekki-server`.

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let address = std::env::var("DEKKI_INTEROP_ADDR").unwrap_or_else(|_| "127.0.0.1:8080".into());
    let origin =
        std::env::var("DEKKI_INTEROP_ORIGIN").unwrap_or_else(|_| "http://localhost:8081".into());
    let listener = tokio::net::TcpListener::bind(address).await?;
    axum::serve(
        listener,
        dekki_service::http::catalog_router(origin.parse()?),
    )
    .await?;
    Ok(())
}
