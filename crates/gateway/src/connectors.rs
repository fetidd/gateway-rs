use common::{PaymentRequest, PaymentResponse, Iso8583Message, ApacsMessage, TransactionStatus};
use reqwest::Client;
use tokio::net::TcpStream;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use serde_json;
use uuid::Uuid;

pub trait BankConnector: Send + Sync {
    async fn process(&self, req: &PaymentRequest) -> Result<PaymentResponse, String>;
}

pub struct HttpBankConnector {
    client: Client,
    url: String,
}

impl HttpBankConnector {
    pub fn new(url: String) -> Self {
        Self {
            client: Client::new(),
            url,
        }
    }
}

impl BankConnector for HttpBankConnector {
    async fn process(&self, req: &PaymentRequest) -> Result<PaymentResponse, String> {
        let res = self.client.post(&self.url)
            .json(req)
            .send()
            .await
            .map_err(|e| e.to_string())?;

        if !res.status().is_success() {
             return Err(format!("Bank returned error status: {}", res.status()));
        }

        let payment_res: PaymentResponse = res.json()
            .await
            .map_err(|e| e.to_string())?;

        Ok(payment_res)
    }
}

pub struct Iso8583Connector {
    addr: String,
}

impl Iso8583Connector {
    pub fn new(addr: String) -> Self {
        Self { addr }
    }
}

impl BankConnector for Iso8583Connector {
    async fn process(&self, req: &PaymentRequest) -> Result<PaymentResponse, String> {
        let mut stream = TcpStream::connect(&self.addr).await.map_err(|e| e.to_string())?;

        let msg = Iso8583Message {
            mti: "0100".to_string(),
            pan: req.card_number.clone(),
            amount: req.amount,
            audit_number: 123456, // In real world, generate seq num
            response_code: String::new(),
        };

        let msg_bytes = serde_json::to_vec(&msg).map_err(|e| e.to_string())?;
        stream.write_all(&msg_bytes).await.map_err(|e| e.to_string())?;

        let mut buf = [0; 1024];
        let n = stream.read(&mut buf).await.map_err(|e| e.to_string())?;
        
        let resp_msg: Iso8583Message = serde_json::from_slice(&buf[0..n]).map_err(|e| e.to_string())?;
        
        let status = if resp_msg.response_code == "00" {
            TransactionStatus::Approved
        } else {
            TransactionStatus::Declined
        };

        Ok(PaymentResponse {
            transaction_id: Uuid::new_v4(), // Bank didn't return one, generating local reference or would need bank to return one
            status,
        })
    }
}

pub struct ApacsConnector {
    addr: String,
}

impl ApacsConnector {
    pub fn new(addr: String) -> Self {
        Self { addr }
    }
}

impl BankConnector for ApacsConnector {
    async fn process(&self, req: &PaymentRequest) -> Result<PaymentResponse, String> {
        let mut stream = TcpStream::connect(&self.addr).await.map_err(|e| e.to_string())?;

        let msg = ApacsMessage {
            terminal_id: 1111,
            serial_number: 1,
            card_data: req.card_number.clone(),
            amount_pennies: req.amount,
            response_code: String::new(),
        };

        let msg_bytes = serde_json::to_vec(&msg).map_err(|e| e.to_string())?;
        stream.write_all(&msg_bytes).await.map_err(|e| e.to_string())?;

        let mut buf = [0; 1024];
        let n = stream.read(&mut buf).await.map_err(|e| e.to_string())?;
        
        let resp_msg: ApacsMessage = serde_json::from_slice(&buf[0..n]).map_err(|e| e.to_string())?;

        let status = if resp_msg.response_code == "00" {
            TransactionStatus::Approved
        } else {
            TransactionStatus::Declined
        };

        Ok(PaymentResponse {
            transaction_id: Uuid::new_v4(),
            status,
        })
    }
}