//! Application service handles shared by MCP tools.

use kas_app::{
    AgentService, Deps, MailboxService, ModelCatalogService, ProjectService, SettingsService,
    TaskService,
};
use std::sync::Arc;

/// Services MCP tools call into. Construct once at the composition root.
pub struct McpApp {
    agents: Arc<AgentService>,
    mailbox: Arc<MailboxService>,
    settings: Arc<SettingsService>,
    model_catalog: Arc<ModelCatalogService>,
    projects: ProjectService,
    tasks: TaskService,
    deps: Deps,
}

impl Clone for McpApp {
    fn clone(&self) -> Self {
        Self {
            agents: Arc::clone(&self.agents),
            mailbox: Arc::clone(&self.mailbox),
            settings: Arc::clone(&self.settings),
            model_catalog: Arc::clone(&self.model_catalog),
            projects: ProjectService::new(self.deps.clone()),
            tasks: TaskService::new(self.deps.clone()),
            deps: self.deps.clone(),
        }
    }
}

impl McpApp {
    /// Builds handles over shared deps and the process-wide services.
    ///
    /// `agents`, `mailbox`, `settings` and `model_catalog` should be the same instances used by
    /// the UI server so live sessions, delivery, model defaults and catalogs stay consistent.
    #[must_use]
    pub fn new(
        deps: Deps,
        agents: Arc<AgentService>,
        mailbox: Arc<MailboxService>,
        settings: Arc<SettingsService>,
        model_catalog: Arc<ModelCatalogService>,
    ) -> Self {
        Self {
            projects: ProjectService::new(deps.clone()),
            tasks: TaskService::new(deps.clone()),
            agents,
            mailbox,
            settings,
            model_catalog,
            deps,
        }
    }

    /// Agent lifecycle service.
    #[must_use]
    pub fn agents(&self) -> &AgentService {
        &self.agents
    }

    /// Mailbox send/inbox service.
    #[must_use]
    pub fn mailbox(&self) -> &MailboxService {
        &self.mailbox
    }

    /// In-memory model defaults and last-used choices.
    #[must_use]
    pub fn settings(&self) -> &SettingsService {
        &self.settings
    }

    /// Provider model catalog (same instance as the UI server).
    #[must_use]
    pub fn model_catalog(&self) -> &ModelCatalogService {
        &self.model_catalog
    }

    /// Project service.
    #[must_use]
    pub fn projects(&self) -> &ProjectService {
        &self.projects
    }

    /// Task service.
    #[must_use]
    pub fn tasks(&self) -> &TaskService {
        &self.tasks
    }

    /// Underlying deps (for permission listing until `AgentService` exposes it).
    #[must_use]
    pub fn deps(&self) -> &Deps {
        &self.deps
    }
}
