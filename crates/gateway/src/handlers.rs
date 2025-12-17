use axum::{
    extract::State,
    Json,
};
use common::{
    db::save_transaction,
    PaymentRequest, PaymentResponse, Transaction, TransactionStatus,
};
use sqlx::SqlitePool;
use uuid::Uuid;
use chrono::Utc;
use std::sync::Arc;
use crate::connectors::{BankConnector, HttpBankConnector, Iso8583Connector, ApacsConnector};

#[derive(Clone)]
pub struct AppState {
    pub pool: SqlitePool,
    pub http_connector: Arc<HttpBankConnector>,
    pub iso_connector: Arc<Iso8583Connector>,
    pub apacs_connector: Arc<ApacsConnector>,
}

pub async fn handle_payment(
    State(state): State<AppState>,
    Json(payload): Json<PaymentRequest>,
) -> Json<PaymentResponse> {
    let transaction_id = Uuid::new_v4();

    let tx = Transaction {
        id: transaction_id,
        amount: payload.amount,
        currency: payload.currency.clone(),
        card_number: payload.card_number.clone(),
        merchant_id: payload.merchant_id.clone(),
        timestamp: Utc::now(),
        status: TransactionStatus::Pending,
    };

    if let Err(e) = save_transaction(&state.pool, &tx).await {
        return Json(PaymentResponse {
            transaction_id,
            status: TransactionStatus::Error(format!("DB Error: {}", e)),
        });
    }

    let response_result = if payload.card_number.starts_with('4') {
        state.http_connector.process(&payload).await
    } else if payload.card_number.starts_with('5') {
        state.iso_connector.process(&payload).await
    } else {
        state.apacs_connector.process(&payload).await
    };

    let (status, final_tx_id) = match response_result {
        Ok(res) => (res.status, res.transaction_id),
        Err(e) => (TransactionStatus::Error(e), transaction_id),
    };

    // Update DB
    let mut updated_tx = tx.clone();
    updated_tx.status = status.clone();
    
    // In a real system, we'd update, not insert again/overwrite. 
    // My simple save_transaction is an INSERT. 
    // I should probably fix `save_transaction` to support upsert or write a new update function.
    // For this prototype, I'll just insert a new record with same ID if I can, or ignore the error if PK conflict?
    // The DB schema has ID as PK. Insert will fail.
    // I need to fix `common/db.rs` to allow upsert or update.
    
    // Quick fix: Delete and re-insert? Or UPDATE.
    // Let's rely on SQL REPLACE or ON CONFLICT in the query.
    // I will modify `common/db.rs` to use `INSERT OR REPLACE` or just `REPLACE`.
    
    if let Err(e) = save_transaction(&state.pool, &updated_tx).await {
         // Log error but return what we have
         tracing::error!("Failed to update transaction: {}", e);
    }

    Json(PaymentResponse {
        transaction_id: final_tx_id,
        status,
    })
}
