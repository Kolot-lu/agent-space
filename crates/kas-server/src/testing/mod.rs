//! Shared helpers for UI WebSocket integration tests (feature `testing`).

#![allow(
    clippy::doc_markdown,
    clippy::expect_used,
    clippy::missing_panics_doc,
    clippy::panic,
    clippy::unwrap_used
)]

mod ws;

use crate::DoctorRunner;
use kas_app::testing::FakeSettingsRepo;
use kas_app::{
    AgentService, CoordinatorService, Deps, DoctorReport, MailboxService, ProviderHealth,
    SettingsService, ToolHealth,
};
use kas_domain::{ModelDefaults, ProviderId};
use std::sync::Arc;

pub use ws::{
    CreateListResult, WsStream, connect, create_project_and_await_list, create_spawn_and_list_idle,
    expect_agent_response, expect_agents_list_contains, expect_project_response, expect_welcome,
    recv_server, recv_server_timeout, send_client, send_request,
};

/// Builds the same shared [`AgentService`]/[`MailboxService`]/[`CoordinatorService`] graph
/// `kas-daemon::compose` wires, for tests that need a bare [`crate::UiServer`] without a full
/// `kas-daemon` compose.
///
/// # Panics
/// Panics when loading the in-memory settings repo fails.
pub async fn test_agent_service(
    deps: Deps,
) -> (
    Arc<AgentService>,
    Arc<MailboxService>,
    Arc<CoordinatorService>,
) {
    let (agents, mailbox) = kas_app::build_agent_graph(deps.clone());
    let model = kas_app::testing::sample_model();
    let settings = Arc::new(
        SettingsService::load(
            Arc::new(FakeSettingsRepo::new()),
            ModelDefaults {
                coordinator: model.clone(),
                worker: model,
            },
        )
        .await
        .expect("load settings"),
    );
    let coordinator = Arc::new(CoordinatorService::new(
        deps,
        Arc::clone(&agents),
        Arc::clone(&mailbox),
        settings,
    ));
    (agents, mailbox, coordinator)
}

/// Static doctor runner that reports the fake provider as healthy (WS tests).
#[must_use]
pub fn fake_doctor_runner() -> DoctorRunner {
    Arc::new(|| {
        Box::pin(async {
            DoctorReport {
                providers: vec![ProviderHealth {
                    provider: ProviderId::new("fake").expect("provider"),
                    installed: true,
                    version: Some("fake".into()),
                    logged_in: Some(true),
                    problems: Vec::new(),
                    fix_hint: None,
                }],
                tools: vec![ToolHealth {
                    name: "git".into(),
                    installed: true,
                    version: Some("test".into()),
                    fix_hint: None,
                }],
            }
        })
    })
}
