use serde::{Deserialize, Serialize};
use uuid::Uuid;
use chrono::{DateTime, Utc};

pub mod db;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Transaction {
    pub id: Uuid,
    pub amount: u64, // In cents
    pub currency: String,
    pub card_number: String,
    pub merchant_id: String,
    pub timestamp: DateTime<Utc>,
    pub status: TransactionStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum TransactionStatus {
    Pending,
    Approved,
    Declined,
    Error(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaymentRequest {
    pub amount: u64,
    pub currency: String,
    pub card_number: String,
    pub merchant_id: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaymentResponse {
    pub transaction_id: Uuid,
    pub status: TransactionStatus,
}

// Simplified ISO8583-like struct for TCP communication
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Iso8583Message {
    pub mti: String, // Message Type Indicator
    pub pan: String, // Primary Account Number
    pub amount: u64,
    pub audit_number: u32,
    pub response_code: String,
}

// Simplified APACS-like struct for TCP communication
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApacsMessage {
    pub terminal_id: u32,
    pub serial_number: u32,
    pub card_data: String,
    pub amount_pennies: u64,
    pub response_code: String,
}