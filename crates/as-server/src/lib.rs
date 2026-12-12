//! HTTP server: the MCP endpoint and the WebSocket UI API.
//!
//! Serves the HTTP surface: the MCP endpoint and the WebSocket UI API. Mapping between
//! application types and `as-protocol` DTOs lives only in this crate's mapping module. It does
//! not own domain rules or compose the process binary.

mod auth;
mod error;
mod handle;
mod mapping;
mod ui_ws;

#[cfg(feature = "testing")]
pub mod testing;

pub use error::ServerError;

use as_app::{AgentService, Deps};
use std::sync::Arc;
use ui_ws::UiState;

/// Axum UI WebSocket server bound by the caller.
pub struct UiServer {
    deps: Deps,
    agents: Arc<AgentService>,
    token: Arc<str>,
}

impl UiServer {
    /// Creates a server that authenticates UI clients with `token`.
    ///
    /// Builds a process-wide [`AgentService`] (shared live sessions) from `deps`.
    #[must_use]
    pub fn new(deps: Deps, token: String) -> Self {
        let agents = handle::build_agent_service(deps.clone());
        Self {
            deps,
            agents,
            token: Arc::from(token),
        }
    }

    /// Axum router with `GET /ui` websocket upgrade. Bind address chosen by caller.
    pub fn router(self) -> axum::Router {
        ui_ws::router(UiState {
            deps: self.deps,
            agents: self.agents,
            token: self.token,
        })
    }
}
