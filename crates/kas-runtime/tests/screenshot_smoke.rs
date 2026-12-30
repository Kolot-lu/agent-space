//! The real headless browser against a page served from loopback; skipped when none is installed.

// The skip reason must show in the test log.
#![allow(clippy::expect_used, clippy::unwrap_used, clippy::print_stdout)]

use kas_app::ScreenshotTaker;
use kas_app::testing::InMemoryPreviewRepo;
use kas_runtime::ChromeScreenshotTaker;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const PAGE: &str = "<!doctype html><title>t</title><body style=\"background:#246\"><h1>ready</h1>";

async fn serve(listener: TcpListener) {
    loop {
        let Ok((mut socket, _)) = listener.accept().await else {
            return;
        };
        tokio::spawn(async move {
            let mut buffer = [0_u8; 2048];
            let _ = socket.read(&mut buffer).await;
            let reply = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{PAGE}",
                PAGE.len()
            );
            let _ = socket.write_all(reply.as_bytes()).await;
        });
    }
}

#[tokio::test]
async fn captures_a_loopback_page() {
    // A cold browser profile on a busy CI machine takes far longer than the 20 s a user waits;
    // the shot ends when the browser exits, so a generous budget only matters when it hangs.
    let taker = ChromeScreenshotTaker::new(Arc::new(InMemoryPreviewRepo::new()))
        .with_timeout(Duration::from_secs(120));
    let Some(browser) = taker.browser(None) else {
        println!("skipped: no browser");
        return;
    };
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let port = listener.local_addr().expect("addr").port();
    let server = tokio::spawn(serve(listener));
    let png = taker
        .capture(&format!("http://127.0.0.1:{port}/"), (800, 600), 500)
        .await
        .expect("capture");
    server.abort();
    println!("captured {} bytes with {}", png.len(), browser.display());
    assert!(png.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]));
    assert!(png.len() > 100);
}
