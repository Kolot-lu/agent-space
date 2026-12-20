//! Process-wide service graph assembled during compose.

use super::Composed;
use super::wiring::build_mcp_surface;
use crate::doctor::collect_report_with_setup;
use crate::memory_settings::save_semantic_search;
use kas_app::ports::Embedder;
use kas_app::services::{ContextService, MemoryService};
use kas_app::{
    AgentService, CheckpointService, CommandService, CoordinatorService, DataService, Deps,
    LimitService, MailboxService, ModelCatalogService, OverlapService, PanicService,
    ProviderSetupService, ResourceGovernor, ReviewService, SettingsService, StorageService,
};
use kas_embed::SwitchableEmbedder;
use kas_mcp::TokenRegistry;
use kas_server::{
    DaemonIdentity, DoctorRunner, SetSemanticSearch, ShutdownHandle, UiHost, UiServer,
};
use std::path::PathBuf;
use std::sync::Arc;
use time::UtcOffset;
use tokio::net::TcpListener;

/// Process-wide services built before mounting `/ui` and `/mcp`.
pub(super) struct AppServices {
    pub(super) agents: Arc<AgentService>,
    pub(super) mailbox: Arc<MailboxService>,
    pub(super) commands: Arc<CommandService>,
    pub(super) governor: Arc<ResourceGovernor>,
    pub(super) storage: Arc<StorageService>,
    pub(super) overlap: Arc<OverlapService>,
    pub(super) panic: Arc<PanicService>,
    pub(super) review: Arc<ReviewService>,
    pub(super) checkpoints: Arc<CheckpointService>,
    pub(super) data: Arc<DataService>,
    pub(super) limits: Arc<LimitService>,
    pub(super) settings: Arc<SettingsService>,
    pub(super) provider_setup: Arc<ProviderSetupService>,
    pub(super) model_catalog: Arc<ModelCatalogService>,
    pub(super) memory: Arc<MemoryService>,
    pub(super) context: Arc<ContextService>,
    pub(super) embedder: Arc<SwitchableEmbedder>,
    pub(super) data_dir: PathBuf,
    pub(super) coordinator: Arc<CoordinatorService>,
    pub(super) local_offset: UtcOffset,
}

impl AppServices {
    pub(super) fn into_composed(
        self,
        deps: Deps,
        mcp_tokens: Arc<TokenRegistry>,
        listener: TcpListener,
        ui_token: String,
    ) -> Composed {
        let mcp = build_mcp_surface(Arc::clone(&mcp_tokens), &deps, &self);
        let shutdown = ShutdownHandle::new();
        let doctor_connector = Arc::clone(&deps.connector);
        let doctor_setup = Arc::clone(&self.provider_setup);
        let doctor: DoctorRunner = Arc::new(move || {
            let connector = Arc::clone(&doctor_connector);
            let setup = Arc::clone(&doctor_setup);
            Box::pin(async move {
                collect_report_with_setup(connector.as_ref(), Some(setup.as_ref())).await
            })
        });
        let set_semantic_search =
            semantic_search_control(self.data_dir.clone(), Arc::clone(&self.embedder));
        let server = UiServer::new(
            deps.clone(),
            Arc::clone(&self.agents),
            Arc::clone(&self.mailbox),
            Arc::clone(&self.coordinator),
            Arc::clone(&self.settings),
            UiHost {
                commands: Arc::clone(&self.commands),
                panic: Arc::clone(&self.panic),
                review: Arc::clone(&self.review),
                checkpoints: Arc::clone(&self.checkpoints),
                data: Arc::clone(&self.data),
                limits: Arc::clone(&self.limits),
                setup: Arc::clone(&self.provider_setup),
                model_catalog: Arc::clone(&self.model_catalog),
                memory: Arc::clone(&self.memory),
                governor: Arc::clone(&self.governor),
                storage: Arc::clone(&self.storage),
                overlap: Arc::clone(&self.overlap),
                set_semantic_search,
                doctor,
                identity: DaemonIdentity {
                    version: env!("CARGO_PKG_VERSION").to_owned(),
                    build_id: crate::process_identity(),
                },
                shutdown: shutdown.clone(),
            },
            ui_token,
        );
        Composed {
            deps,
            agents: self.agents,
            mailbox: self.mailbox,
            commands: self.commands,
            governor: self.governor,
            settings: self.settings,
            provider_setup: self.provider_setup,
            model_catalog: self.model_catalog,
            memory: self.memory,
            context: self.context,
            mcp_tokens,
            listener,
            shutdown,
            server,
            mcp,
        }
    }
}

fn semantic_search_control(
    data_dir: PathBuf,
    embedder: Arc<SwitchableEmbedder>,
) -> SetSemanticSearch {
    Arc::new(move |enabled| {
        let data_dir = data_dir.clone();
        let embedder = Arc::clone(&embedder);
        Box::pin(async move {
            save_semantic_search(&data_dir, enabled)
                .map_err(|err| kas_app::AppError::Provider(err.to_string()))?;
            embedder.set_enabled(enabled);
            let status = Embedder::status(embedder.as_ref()).await;
            Ok((enabled, status))
        })
    })
}
