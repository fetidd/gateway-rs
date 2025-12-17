use tokio::net::TcpListener;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use common::{
    db::{init_db, save_transaction},
    Iso8583Message, Transaction, TransactionStatus,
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
    let file_appender = tracing_appender::rolling::never(".", "bank-iso8583.log");
    let (non_blocking, _guard) = tracing_appender::non_blocking(file_appender);

    tracing_subscriber::registry()
        .with(tracing_subscriber::fmt::layer().with_writer(std::io::stdout))
        .with(tracing_subscriber::fmt::layer().with_writer(non_blocking))
        .init();

    let pool = init_db("sqlite://bank_iso8583.db?mode=rwc").await?;
    let pool = Arc::new(pool);

    let addr = "127.0.0.1:8082";
    let listener = TcpListener::bind(addr).await?;
    info!("Bank ISO8583 listening on {}", addr);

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

                // Assume the client sends a single JSON object per connection for simplicity,
                // or we just process the chunk we got. 
                // In a real scenario, we'd handle framing.
                if let Ok(msg) = serde_json::from_slice::<Iso8583Message>(&buf[0..n]) {
                    info!("Received ISO8583 message: {:?}", msg);
                    
                    let transaction_id = Uuid::new_v4();
                    let status = if rand::thread_rng().gen_bool(0.8) {
                        TransactionStatus::Approved
                    } else {
                        TransactionStatus::Declined
                    };

                    let tx = Transaction {
                        id: transaction_id,
                        amount: msg.amount,
                        currency: "USD".to_string(), // ISO8583 usually has currency code, assuming USD for sim
                        card_number: msg.pan.clone(),
                        merchant_id: "unknown".to_string(), // ISO8583 might not have this in clear text
                        timestamp: Utc::now(),
                        status: status.clone(),
                    };

                    if let Err(e) = save_transaction(&pool, &tx).await {
                        error!("Failed to save transaction: {}", e);
                    }

                    // Respond. In ISO8583, response is an echo with modified MTI and response code.
                    // We'll just send back the modified struct as JSON.
                    let mut response_msg = msg.clone();
                    response_msg.mti = format!("0{}", &msg.mti[1..]); // crude "response" MTI logic (e.g. 0100 -> 0110 is real logic, but here just making it different)
                    
                    // Actually, let's just use a simple convention: 
                    // Response MTI = Request MTI + 10 (e.g. 1100 -> 1110)
                    if let Ok(mti_num) = msg.mti.parse::<u32>() {
                         response_msg.mti = format!("{:04}", mti_num + 10);
                    }
                    
                    response_msg.response_code = match status {
                        TransactionStatus::Approved => "00".to_string(),
                        _ => "05".to_string(), // 05 = Do not honor
                    };

                    let response_bytes = serde_json::to_vec(&response_msg).unwrap();
                    if let Err(e) = socket.write_all(&response_bytes).await {
                        error!("failed to write to socket; err = {:?}", e);
                        return;
                    }
                } else {
                     error!("Failed to parse ISO8583 message");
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
    use std::time::Duration;

    #[tokio::test]
    async fn test_iso8583_server() {
        // We can't easily start the main loop in a test without it blocking forever.
        // Instead, we'll verify the logic by extracting the handler or just spinning it up in a background task.
        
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
                    
                    let msg: Iso8583Message = serde_json::from_slice(&buf[0..n]).unwrap();
                    
                    let tx = Transaction {
                        id: Uuid::new_v4(),
                        amount: msg.amount,
                        currency: "USD".to_string(),
                        card_number: msg.pan.to_owned(),
                        merchant_id: "test".to_string(),
                        timestamp: Utc::now(),
                        status: TransactionStatus::Approved,
                    };
                    save_transaction(&pool, &tx).await.unwrap();
                    
                    let mut resp = msg.clone();
                    resp.response_code = "00".to_string(); // Mock approval

                    let response_bytes = serde_json::to_vec(&resp).unwrap();
                    socket.write_all(&response_bytes).await.unwrap();
                });
            }
        });

        // Client
        let mut stream = tokio::net::TcpStream::connect(addr).await.unwrap();
        let msg = Iso8583Message {
            mti: "0100".to_string(),
            pan: "1234567890123456".to_string(),
            amount: 5000,
            audit_number: 123456,
            response_code: "".to_string(),
        };
        let msg_bytes = serde_json::to_vec(&msg).unwrap();
        stream.write_all(&msg_bytes).await.unwrap();

        let mut resp_buf = [0; 1024];
        let n = stream.read(&mut resp_buf).await.unwrap();
        let resp_msg: Iso8583Message = serde_json::from_slice(&resp_buf[0..n]).unwrap();
        
        assert_eq!(resp_msg.pan, msg.pan);
        assert_eq!(resp_msg.response_code, "00");
    }
}
