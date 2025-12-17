use axum::{
    routing::post,
    Router,
};
use common::db::init_db;
use std::net::SocketAddr;
use std::sync::Arc;
use tracing::info;
use tower_http::cors::CorsLayer;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

mod connectors;
mod handlers;

use connectors::{HttpBankConnector, Iso8583Connector, ApacsConnector};
use handlers::{handle_payment, AppState};

#[tokio::main]
async fn main() {
    let file_appender = tracing_appender::rolling::never(".", "gateway.log");
    let (non_blocking, _guard) = tracing_appender::non_blocking(file_appender);

    tracing_subscriber::registry()
        .with(tracing_subscriber::fmt::layer().with_writer(std::io::stdout))
        .with(tracing_subscriber::fmt::layer().with_writer(non_blocking))
        .init();

    let pool = init_db("sqlite://gateway.db?mode=rwc").await.expect("Failed to init db");

    let http_connector = Arc::new(HttpBankConnector::new("http://127.0.0.1:8081/process".to_string()));
    let iso_connector = Arc::new(Iso8583Connector::new("127.0.0.1:8082".to_string()));
    let apacs_connector = Arc::new(ApacsConnector::new("127.0.0.1:8083".to_string()));

    let state = AppState {
        pool,
        http_connector,
        iso_connector,
        apacs_connector,
    };

    let app = Router::new()
        .route("/pay", post(handle_payment))
        .layer(CorsLayer::permissive())
        .with_state(state);

    let addr = SocketAddr::from(([127, 0, 0, 1], 8080));
    info!("Gateway listening on {}", addr);
    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}