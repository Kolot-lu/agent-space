//! HTTP server: the MCP endpoint and the WebSocket UI API.
//!
//! Serves the HTTP surface: the MCP endpoint and the WebSocket UI API. Mapping between
//! application types and `kas-protocol` DTOs lives only in this crate's mapping module. It does
//! not own domain rules or compose the process binary.

mod auth;
mod doctor;
mod error;
mod handle;
mod mapping;
mod ui_ws;

#[cfg(feature = "testing")]
pub mod testing;

pub use doctor::DoctorRunner;
pub use error::ServerError;

use kas_app::{
    AgentService, CoordinatorService, Deps, MailboxService, ModelCatalogService,
    ProviderSetupService, SettingsService,
};
use std::sync::Arc;
use ui_ws::UiState;

/// Daemon-injected pieces the UI socket needs besides the shared services.
pub struct UiHost {
    /// Provider setup status, chosen binary and API keys.
    pub setup: Arc<ProviderSetupService>,
    /// Live / stored model catalogs.
    pub model_catalog: Arc<ModelCatalogService>,
    /// Health report runner, so this crate never depends on the daemon.
    pub doctor: DoctorRunner,
}

/// Axum UI WebSocket server bound by the caller.
pub struct UiServer {
    deps: Deps,
    agents: Arc<AgentService>,
    mailbox: Arc<MailboxService>,
    coordinator: Arc<CoordinatorService>,
    settings: Arc<SettingsService>,
    setup: Arc<ProviderSetupService>,
    model_catalog: Arc<ModelCatalogService>,
    doctor: DoctorRunner,
    token: Arc<str>,
}

impl UiServer {
    /// Creates a server that authenticates UI clients with `token`.
    ///
    /// `agents`, `mailbox`, `coordinator` and `settings` are the process-wide services (shared live
    /// sessions, coordinator lifecycle and model defaults), built once at the composition root and
    /// shared with every other surface (MCP) that needs the same sessions. `host` carries the
    /// setup service and the doctor runner so this crate never depends on kas-daemon types.
    #[must_use]
    pub fn new(
        deps: Deps,
        agents: Arc<AgentService>,
        mailbox: Arc<MailboxService>,
        coordinator: Arc<CoordinatorService>,
        settings: Arc<SettingsService>,
        host: UiHost,
        token: String,
    ) -> Self {
        Self {
            deps,
            agents,
            mailbox,
            coordinator,
            settings,
            setup: host.setup,
            model_catalog: host.model_catalog,
            doctor: host.doctor,
            token: Arc::from(token),
        }
    }

    /// Axum router with `GET /ui` websocket upgrade. Bind address chosen by caller.
    pub fn router(self) -> axum::Router {
        ui_ws::router(UiState {
            deps: self.deps,
            agents: self.agents,
            mailbox: self.mailbox,
            coordinator: self.coordinator,
            settings: self.settings,
            setup: self.setup,
            model_catalog: self.model_catalog,
            doctor: self.doctor,
            token: self.token,
        })
    }
}
