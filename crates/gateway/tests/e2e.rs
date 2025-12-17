use reqwest::Client;
use std::process::{Child, Command, Stdio};
use std::time::Duration;
use tokio::time::sleep;
use common::{PaymentRequest, PaymentResponse};
use std::env;
use std::path::PathBuf;

struct ProcessGuard(Child);

impl Drop for ProcessGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
    }
}

async fn wait_for_port(port: u16) {
    for _ in 0..30 {
        if std::net::TcpStream::connect(("127.0.0.1", port)).is_ok() {
            return;
        }
        sleep(Duration::from_millis(100)).await;
    }
    panic!("Port {} did not become available", port);
}

#[tokio::test]
async fn test_end_to_end_flow() {
    // Build everything first
    let status = Command::new("cargo")
        .arg("build")
        .status()
        .expect("Failed to build");
    assert!(status.success());

    // Resolve paths
    // We assume this test is run from `crates/gateway` or root.
    // Let's find the workspace root relative to the test binary or CWD.
    // Easiest is to assume standard layout.
    
    let current_dir = env::current_dir().unwrap();
    println!("Test CWD: {:?}", current_dir);

    // If we are in crates/gateway, root is ../..
    // If we are in root, root is .
    let root_dir = if current_dir.ends_with("crates/gateway") {
        current_dir.parent().unwrap().parent().unwrap().to_path_buf()
    } else {
        current_dir.clone()
    };
    
    let target_dir = root_dir.join("target/debug");
    
    let bank_http_bin = target_dir.join("bank-http");
    let bank_iso_bin = target_dir.join("bank-iso8583");
    let bank_apacs_bin = target_dir.join("bank-apacs");
    let gateway_bin = target_dir.join("gateway");

    println!("Root dir: {:?}", root_dir);

    let _bank_http = ProcessGuard(Command::new(&bank_http_bin)
        .current_dir(&root_dir)
        .spawn().expect("Failed to start bank-http"));
    wait_for_port(8081).await;

    let _bank_iso = ProcessGuard(Command::new(&bank_iso_bin)
        .current_dir(&root_dir)
        .spawn().expect("Failed to start bank-iso"));
    wait_for_port(8082).await;

    let _bank_apacs = ProcessGuard(Command::new(&bank_apacs_bin)
        .current_dir(&root_dir)
        .spawn().expect("Failed to start bank-apacs"));
    wait_for_port(8083).await;

    let _gateway = ProcessGuard(Command::new(&gateway_bin)
        .current_dir(&root_dir)
        .spawn().expect("Failed to start gateway"));
    wait_for_port(8080).await;

    let client = Client::new();

    // Test Case 1: HTTP Bank (Card starts with 4)
    let req_http = PaymentRequest {
        amount: 1000,
        currency: "USD".to_string(),
        card_number: "4111222233334444".to_string(),
        merchant_id: "e2e_test".to_string(),
    };
    let res = client.post("http://127.0.0.1:8080/pay")
        .json(&req_http)
        .send()
        .await
        .expect("Failed to send request");
    assert!(res.status().is_success());
    let payment_res: PaymentResponse = res.json().await.unwrap();
    println!("HTTP Bank Response: {:?}", payment_res);

    // Test Case 2: ISO Bank (Card starts with 5)
    let req_iso = PaymentRequest {
        amount: 2000,
        currency: "USD".to_string(),
        card_number: "5111222233334444".to_string(),
        merchant_id: "e2e_test".to_string(),
    };
    let res = client.post("http://127.0.0.1:8080/pay")
        .json(&req_iso)
        .send()
        .await
        .expect("Failed to send request");
    assert!(res.status().is_success());
    let payment_res: PaymentResponse = res.json().await.unwrap();
    println!("ISO Bank Response: {:?}", payment_res);

    // Test Case 3: APACS Bank (Other)
    let req_apacs = PaymentRequest {
        amount: 3000,
        currency: "GBP".to_string(),
        card_number: "3111222233334444".to_string(),
        merchant_id: "e2e_test".to_string(),
    };
    let res = client.post("http://127.0.0.1:8080/pay")
        .json(&req_apacs)
        .send()
        .await
        .expect("Failed to send request");
    assert!(res.status().is_success());
    let payment_res: PaymentResponse = res.json().await.unwrap();
    println!("APACS Bank Response: {:?}", payment_res);
}