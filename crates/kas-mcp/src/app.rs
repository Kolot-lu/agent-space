//! Application service handles shared by MCP tools.

use kas_app::{AgentService, Deps, MailboxService, ProjectService, SettingsService, TaskService};
use std::sync::Arc;

/// Services MCP tools call into. Construct once at the composition root.
pub struct McpApp {
    agents: Arc<AgentService>,
    mailbox: Arc<MailboxService>,
    settings: Arc<SettingsService>,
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
            projects: ProjectService::new(self.deps.clone()),
            tasks: TaskService::new(self.deps.clone()),
            deps: self.deps.clone(),
        }
    }
}

impl McpApp {
    /// Builds handles over shared deps and the process-wide agent/mailbox/settings services.
    ///
    /// `agents`, `mailbox` and `settings` should be the same instances used by the UI server so
    /// live sessions, delivery and model defaults stay consistent.
    #[must_use]
    pub fn new(
        deps: Deps,
        agents: Arc<AgentService>,
        mailbox: Arc<MailboxService>,
        settings: Arc<SettingsService>,
    ) -> Self {
        Self {
            projects: ProjectService::new(deps.clone()),
            tasks: TaskService::new(deps.clone()),
            agents,
            mailbox,
            settings,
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
