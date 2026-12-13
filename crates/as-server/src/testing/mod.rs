//! Shared helpers for UI WebSocket integration tests (feature `testing`).

#![allow(
    clippy::doc_markdown,
    clippy::expect_used,
    clippy::missing_panics_doc,
    clippy::panic,
    clippy::unwrap_used
)]

mod ws;

use as_app::{AgentService, CoordinatorService, Deps, ModelDefaults, SettingsService};
use std::sync::Arc;

pub use ws::{
    CreateListResult, WsStream, connect, create_project_and_await_list, create_spawn_and_list_idle,
    expect_agent_response, expect_agents_list_contains, expect_project_response, expect_welcome,
    recv_server, recv_server_timeout, send_client, send_request,
};

/// Builds the same shared [`AgentService`]/[`CoordinatorService`] graph `as-daemon::compose`
/// wires, for tests that need a bare [`crate::UiServer`] without a full `as-daemon` compose.
#[must_use]
pub fn test_agent_service(deps: Deps) -> (Arc<AgentService>, Arc<CoordinatorService>) {
    let (agents, mailbox) = as_app::build_agent_graph(deps.clone());
    let model = as_app::testing::sample_model();
    let settings = Arc::new(SettingsService::new(ModelDefaults {
        coordinator: model.clone(),
        worker: model,
    }));
    let coordinator = Arc::new(CoordinatorService::new(
        deps,
        Arc::clone(&agents),
        mailbox,
        settings,
    ));
    (agents, coordinator)
}
