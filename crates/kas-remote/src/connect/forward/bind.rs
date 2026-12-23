//! Choosing and binding the local port of a forward.

use super::tunnel::ForwardError;
use std::io::ErrorKind;
use std::net::Ipv4Addr;
use tokio::net::TcpListener;

/// Binds `127.0.0.1` only.
///
/// With no explicit port the remote port is tried first and an ephemeral port is the fallback;
/// an explicit port that is taken or forbidden is an error. Ports in `avoid` are never bound.
pub(super) async fn bind_local(
    explicit: Option<u16>,
    remote_port: u16,
    avoid: &[u16],
) -> Result<TcpListener, ForwardError> {
    let wanted = explicit.unwrap_or(remote_port);
    if avoid.contains(&wanted) {
        return match explicit {
            Some(port) => Err(ForwardError::LocalPort(format!(
                "local port {port} is reserved"
            ))),
            None => ephemeral(avoid).await,
        };
    }
    match TcpListener::bind((Ipv4Addr::LOCALHOST, wanted)).await {
        Ok(listener) => Ok(listener),
        Err(err) if err.kind() == ErrorKind::AddrInUse && explicit.is_none() => {
            ephemeral(avoid).await
        }
        Err(err) if err.kind() == ErrorKind::AddrInUse => Err(ForwardError::LocalPort(format!(
            "local port {wanted} is already in use"
        ))),
        Err(err) => Err(ForwardError::LocalPort(format!(
            "could not open local port {wanted}: {err}"
        ))),
    }
}

async fn ephemeral(avoid: &[u16]) -> Result<TcpListener, ForwardError> {
    let io = |err: std::io::Error| ForwardError::LocalPort(format!("no local port free: {err}"));
    loop {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))
            .await
            .map_err(io)?;
        let port = listener.local_addr().map_err(io)?.port();
        if !avoid.contains(&port) {
            return Ok(listener);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn the_listener_is_bound_to_loopback_only() {
        let listener = bind_local(None, 0, &[]).await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        assert_eq!(addr.ip(), Ipv4Addr::LOCALHOST);
    }

    #[tokio::test]
    async fn the_remote_port_is_kept_when_free_and_replaced_when_taken() {
        let first = bind_local(None, 0, &[]).await.expect("bind");
        let port = first.local_addr().expect("addr").port();
        let second = bind_local(None, port, &[]).await.expect("fallback");
        assert_ne!(second.local_addr().expect("addr").port(), port);
        drop(first);
        let third = bind_local(None, port, &[]).await.expect("free again");
        assert_eq!(third.local_addr().expect("addr").port(), port);
    }

    #[tokio::test]
    async fn avoided_ports_are_never_bound() {
        let probe = bind_local(None, 0, &[]).await.expect("bind");
        let port = probe.local_addr().expect("addr").port();
        drop(probe);
        let listener = bind_local(None, port, &[port]).await.expect("ephemeral");
        assert_ne!(listener.local_addr().expect("addr").port(), port);
        let refused = bind_local(Some(port), 1, &[port]).await;
        assert!(matches!(refused, Err(ForwardError::LocalPort(_))));
    }
}
