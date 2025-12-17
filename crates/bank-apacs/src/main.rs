use tokio::net::TcpListener;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use common::{
    db::{init_db, save_transaction},
    ApacsMessage, Transaction, TransactionStatus,
};
use sqlx::SqlitePool;
use uuid::Uuid;
use chrono::Utc;
use rand::Rng;
use tracing::{info, error};
use std::sync::Arc;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let file_appender = tracing_appender::rolling::never(".", "bank-apacs.log");
    let (non_blocking, _guard) = tracing_appender::non_blocking(file_appender);

    tracing_subscriber::registry()
        .with(tracing_subscriber::fmt::layer().with_writer(std::io::stdout))
        .with(tracing_subscriber::fmt::layer().with_writer(non_blocking))
        .init();

    let pool = init_db("sqlite://bank_apacs.db?mode=rwc").await?;
    let pool = Arc::new(pool);

    let addr = "127.0.0.1:8083";
    let listener = TcpListener::bind(addr).await?;
    info!("Bank APACS listening on {}", addr);

    loop {
        let (mut socket, _) = listener.accept().await?;
        let pool = pool.clone();

        tokio::spawn(async move {
            let mut buf = [0; 1024];
            loop {
                let n = match socket.read(&mut buf).await {
                    Ok(n) if n == 0 => return,
                    Ok(n) => n,
                    Err(e) => {
                        error!("failed to read from socket; err = {:?}", e);
                        return;
                    }
                };

                if let Ok(msg) = serde_json::from_slice::<ApacsMessage>(&buf[0..n]) {
                    info!("Received APACS message: {:?}", msg);
                    
                    let transaction_id = Uuid::new_v4();
                    let status = if rand::thread_rng().gen_bool(0.8) {
                        TransactionStatus::Approved
                    } else {
                        TransactionStatus::Declined
                    };

                    let tx = Transaction {
                        id: transaction_id,
                        amount: msg.amount_pennies,
                        currency: "GBP".to_string(),
                        card_number: msg.card_data.clone(),
                        merchant_id: format!("term_{}", msg.terminal_id),
                        timestamp: Utc::now(),
                        status: status.clone(),
                    };

                    if let Err(e) = save_transaction(&pool, &tx).await {
                        error!("Failed to save transaction: {}", e);
                    }

                    // Respond. 
                    let mut response_msg = msg.clone(); 
                    response_msg.response_code = match status {
                        TransactionStatus::Approved => "00".to_string(),
                        _ => "DECLINE".to_string(),
                    };
                    
                    let response_bytes = serde_json::to_vec(&response_msg).unwrap();
                    if let Err(e) = socket.write_all(&response_bytes).await {
                        error!("failed to write to socket; err = {:?}", e);
                        return;
                    }
                } else {
                     error!("Failed to parse APACS message");
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    #[tokio::test]
    async fn test_apacs_server() {
        let pool = init_db("sqlite::memory:").await.unwrap();
        let pool = Arc::new(pool);
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        tokio::spawn(async move {
            loop {
                let (mut socket, _) = listener.accept().await.unwrap();
                let pool = pool.clone();
                
                tokio::spawn(async move {
                    let mut buf = [0; 1024];
                    let n = socket.read(&mut buf).await.unwrap();
                    if n == 0 { return; }
                    
                    let msg: ApacsMessage = serde_json::from_slice(&buf[0..n]).unwrap();
                    
                    let tx = Transaction {
                        id: Uuid::new_v4(),
                        amount: msg.amount_pennies,
                        currency: "GBP".to_string(),
                        card_number: msg.card_data.clone(),
                        merchant_id: format!("{}", msg.terminal_id),
                        timestamp: Utc::now(),
                        status: TransactionStatus::Approved,
                    };
                    save_transaction(&pool, &tx).await.unwrap();
                    
                    let mut resp = msg.clone();
                    resp.response_code = "00".to_string();

                    let response_bytes = serde_json::to_vec(&resp).unwrap();
                    socket.write_all(&response_bytes).await.unwrap();
                });
            }
        });

        // Client
        let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        let msg = ApacsMessage {
            terminal_id: 1234,
            serial_number: 99,
            card_data: "4444555566667777".to_string(),
            amount_pennies: 1000,
            response_code: "".to_string(),
        };
        let msg_bytes = serde_json::to_vec(&msg).unwrap();
        stream.write_all(&msg_bytes).await.unwrap();

        let mut resp_buf = [0; 1024];
        let n = stream.read(&mut resp_buf).await.unwrap();
        let resp_msg: ApacsMessage = serde_json::from_slice(&resp_buf[0..n]).unwrap();
        
        assert_eq!(resp_msg.card_data, msg.card_data);
        assert_eq!(resp_msg.response_code, "00");
    }
}
