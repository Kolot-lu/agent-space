//! Whether a local process still listens on a TCP address.

use std::net::SocketAddr;
use std::time::Duration;

/// Whether something accepts TCP connections on `addr` within half a second.
pub(super) async fn listening(addr: SocketAddr) -> bool {
    let connect = tokio::net::TcpStream::connect(addr);
    matches!(
        tokio::time::timeout(Duration::from_millis(500), connect).await,
        Ok(Ok(_))
    )
}

/// Waits until nothing listens on `addr`; false when it still does after `wait`.
pub(super) async fn gone(addr: SocketAddr, wait: Duration) -> bool {
    let deadline = tokio::time::Instant::now() + wait;
    while tokio::time::Instant::now() < deadline {
        if !listening(addr).await {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    !listening(addr).await
}

/// Resolves once `addr` stopped answering `misses` checks in a row, `every` apart.
pub(super) async fn stopped_answering(addr: SocketAddr, every: Duration, misses: u32) {
    let mut in_a_row = 0;
    while in_a_row < misses {
        tokio::time::sleep(every).await;
        in_a_row = if listening(addr).await {
            0
        } else {
            in_a_row + 1
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn sees_a_listener_and_its_end() {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind");
        let addr = listener.local_addr().expect("addr");
        assert!(listening(addr).await);
        drop(listener);
        assert!(gone(addr, Duration::from_secs(2)).await);
        stopped_answering(addr, Duration::from_millis(10), 2).await;
    }
}
