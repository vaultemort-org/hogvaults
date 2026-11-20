use std::env;

use vaultemort::{create_ui_app, shutdown_signal};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let app = create_ui_app()?;
    let listen_address = env::var("LISTEN_ADDR").unwrap_or_else(|_| "[::]:8000".into());
    let listener = tokio::net::TcpListener::bind(&listen_address).await?;

    println!("Vaultemort listening on {listen_address}");

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    Ok(())
}
