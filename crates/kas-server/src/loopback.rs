//! Guard for endpoints that must never be reachable from a remote peer.

use axum::Router;
use axum::extract::{ConnectInfo, Request};
use axum::http::StatusCode;
use axum::middleware::{self, Next};
use axum::response::{IntoResponse, Response};
use std::net::SocketAddr;

/// Wraps `router` so requests from non-loopback peers get `403`.
///
/// A request without a known peer address is refused too. The listener must be served with
/// `into_make_service_with_connect_info::<SocketAddr>()` for any request to pass.
pub fn require_loopback(router: Router) -> Router {
    router.layer(middleware::from_fn(check_peer))
}

async fn check_peer(request: Request, next: Next) -> Response {
    let loopback = request
        .extensions()
        .get::<ConnectInfo<SocketAddr>>()
        .is_some_and(|ConnectInfo(addr)| addr.ip().is_loopback());
    if loopback {
        next.run(request).await
    } else {
        StatusCode::FORBIDDEN.into_response()
    }
}
