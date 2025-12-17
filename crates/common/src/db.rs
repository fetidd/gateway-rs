use sqlx::sqlite::SqlitePoolOptions;
use sqlx::{Pool, Sqlite};
use crate::{Transaction, TransactionStatus};
use uuid::Uuid;
use chrono::{Utc, DateTime};
use std::str::FromStr;

pub async fn init_db(url: &str) -> Result<Pool<Sqlite>, sqlx::Error> {
    let pool = SqlitePoolOptions::new()
        .max_connections(5)
        .connect(url)
        .await?;

    sqlx::query(
        r#"
        CREATE TABLE IF NOT EXISTS transactions (
            id TEXT PRIMARY KEY,
            amount INTEGER NOT NULL,
            currency TEXT NOT NULL,
            card_number TEXT NOT NULL,
            merchant_id TEXT NOT NULL,
            timestamp TEXT NOT NULL,
            status TEXT NOT NULL,
            error_message TEXT
        );
        "#,
    )
    .execute(&pool)
    .await?;

    Ok(pool)
}

pub async fn save_transaction(pool: &Pool<Sqlite>, tx: &Transaction) -> Result<(), sqlx::Error> {
    let (status_str, error_msg) = match &tx.status {
        TransactionStatus::Pending => ("Pending", None),
        TransactionStatus::Approved => ("Approved", None),
        TransactionStatus::Declined => ("Declined", None),
        TransactionStatus::Error(msg) => ("Error", Some(msg.as_str())),
    };

    sqlx::query(
        r#"
        INSERT OR REPLACE INTO transactions (id, amount, currency, card_number, merchant_id, timestamp, status, error_message)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        "#,
    )
    .bind(tx.id.to_string())
    .bind(tx.amount as i64)
    .bind(&tx.currency)
    .bind(&tx.card_number)
    .bind(&tx.merchant_id)
    .bind(tx.timestamp.to_rfc3339())
    .bind(status_str)
    .bind(error_msg)
    .execute(pool)
    .await?;

    Ok(())
}

pub async fn get_transaction(pool: &Pool<Sqlite>, id: Uuid) -> Result<Option<Transaction>, sqlx::Error> {
    let row = sqlx::query_as::<_, (String, i64, String, String, String, String, String, Option<String>)>(
        "SELECT id, amount, currency, card_number, merchant_id, timestamp, status, error_message FROM transactions WHERE id = $1",
    )
    .bind(id.to_string())
    .fetch_optional(pool)
    .await?;

    if let Some((id_str, amount, currency, card_number, merchant_id, timestamp_str, status_str, error_msg)) = row {
         let status = match status_str.as_str() {
            "Pending" => TransactionStatus::Pending,
            "Approved" => TransactionStatus::Approved,
            "Declined" => TransactionStatus::Declined,
            "Error" => TransactionStatus::Error(error_msg.unwrap_or_default()),
            _ => TransactionStatus::Error(format!("Unknown status: {}", status_str)),
        };

        Ok(Some(Transaction {
            id: Uuid::from_str(&id_str).unwrap_or_default(),
            amount: amount as u64,
            currency,
            card_number,
            merchant_id,
            timestamp: DateTime::parse_from_rfc3339(&timestamp_str).unwrap_or_default().with_timezone(&Utc),
            status,
        }))
    } else {
        Ok(None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use uuid::Uuid;

    #[tokio::test]
    async fn test_db_operations() {
        let pool = init_db("sqlite::memory:").await.expect("Failed to create pool");

        let tx = Transaction {
            id: Uuid::new_v4(),
            amount: 100,
            currency: "USD".to_string(),
            card_number: "1234".to_string(),
            merchant_id: "test_merchant".to_string(),
            timestamp: Utc::now(),
            status: TransactionStatus::Approved,
        };

        save_transaction(&pool, &tx).await.expect("Failed to save transaction");

        let fetched_tx = get_transaction(&pool, tx.id).await.expect("Failed to get transaction").expect("Transaction not found");

        assert_eq!(tx.id, fetched_tx.id);
        assert_eq!(tx.amount, fetched_tx.amount);
        assert_eq!(tx.status, fetched_tx.status);
    }
}
