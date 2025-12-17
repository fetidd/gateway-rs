use axum::{
    routing::post,
    Router,
    Json,
    extract::State,
};
use common::{
    db::{init_db, save_transaction},
    PaymentRequest, PaymentResponse, Transaction, TransactionStatus,
};
use sqlx::SqlitePool;
use std::net::SocketAddr;
use uuid::Uuid;
use chrono::Utc;
use rand::Rng;
use tracing::{info, error};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[tokio::main]
async fn main() {
    let file_appender = tracing_appender::rolling::never(".", "bank-http.log");
    let (non_blocking, _guard) = tracing_appender::non_blocking(file_appender);

    tracing_subscriber::registry()
        .with(tracing_subscriber::fmt::layer().with_writer(std::io::stdout))
        .with(tracing_subscriber::fmt::layer().with_writer(non_blocking))
        .init();

    let pool = init_db("sqlite://bank_http.db?mode=rwc").await.expect("Failed to init db");
    
    let app = Router::new()
        .route("/process", post(process_payment))
        .with_state(pool);

    let addr = SocketAddr::from(([127, 0, 0, 1], 8081));
    info!("Bank HTTP listening on {}", addr);
    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}

async fn process_payment(
    State(pool): State<SqlitePool>,
    Json(payload): Json<PaymentRequest>,
) -> Json<PaymentResponse> {
    info!("Received payment request: {:?}", payload);

    let transaction_id = Uuid::new_v4();
    
    // Simulate processing
    let status = if rand::thread_rng().gen_bool(0.8) {
        TransactionStatus::Approved
    } else {
        TransactionStatus::Declined
    };

    let tx = Transaction {
        id: transaction_id,
        amount: payload.amount,
        currency: payload.currency,
        card_number: payload.card_number,
        merchant_id: payload.merchant_id,
        timestamp: Utc::now(),
        status: status.clone(),
    };

    if let Err(e) = save_transaction(&pool, &tx).await {
        error!("Failed to save transaction: {}", e);
        return Json(PaymentResponse {
            transaction_id,
            status: TransactionStatus::Error(e.to_string()),
        });
    }

    Json(PaymentResponse {
        transaction_id,
        status,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::StatusCode;
    use axum::body::Body;
    use http_body_util::BodyExt; // Requires http-body-util crate, but I can use axum::body::to_bytes
    use axum::http::Request;
    use tower::ServiceExt; // for oneshot

    // Helper to create a test app
    async fn test_app() -> Router {
        let pool = init_db("sqlite::memory:").await.unwrap();
        Router::new()
            .route("/process", post(process_payment))
            .with_state(pool)
    }

    #[tokio::test]
    async fn test_process_payment_success() {
        let app = test_app().await;

        let req_body = serde_json::to_string(&PaymentRequest {
            amount: 100,
            currency: "USD".to_string(),
            card_number: "1234567812345678".to_string(),
            merchant_id: "test_merch".to_string(),
        }).unwrap();

        let response = app
            .oneshot(
                Request::builder()
                    .method("POST")
                    .uri("/process")
                    .header("content-type", "application/json")
                    .body(Body::from(req_body))
                    .unwrap(),
            )
            .await
            .unwrap();

        assert_eq!(response.status(), StatusCode::OK);
        
        let body = axum::body::to_bytes(response.into_body(), usize::MAX).await.unwrap();
        let payment_res: PaymentResponse = serde_json::from_slice(&body).unwrap();
        
        assert!(matches!(payment_res.status, TransactionStatus::Approved | TransactionStatus::Declined));
    }
}
